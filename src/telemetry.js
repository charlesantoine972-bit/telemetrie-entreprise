// Réception des données du plugin (UDP local) + comptage des kilomètres.
// Tourne dans le processus principal : le comptage continue même si la fenêtre est réduite.
const dgram = require('dgram');
const fs = require('fs');
const path = require('path');
const { EventEmitter } = require('events');
const coach = require('./coach');

const PORT = 47311;
const MAX_TICK_KM = 0.5; // au-delà : saut (ferry, train, changement de camion) -> non compté
// Carte : un point de tracé tous les TRAIL_STEP mètres ; au-delà de TRAIL_JUMP, on coupe le trait (ferry, train…)
const TRAIL_STEP = 150, JOB_STEP = 400, TRAIL_JUMP = 3000, TRAIL_MAX = 20000, JOB_PATH_MAX = 300;
const BUS_JOB_COMPLETION_GRACE_MS = 60000; // bus_job.completed peut arriver après l’arrivée au dernier arrêt
// Force G : lissage (le plugin envoie ~10 valeurs/s) et seuils d’à-coup ressentis par les passagers
const G = 9.81, G_SMOOTH = 0.35, JOLT_ON = 0.3, JOLT_OFF = 0.18;
const gameKey = (g) => g === 'ats' ? 'ats' : 'ets2';


// Mission car : lecture tolérante de bus_job (voir src/coach.js).
function busMission(attributes) {
  const b = coach.parseBusJob(attributes);
  if (!b) return null;
  const key = `bus|${b.id || [b.market || '', b.fromId || b.from, b.toId || b.to, b.income || ''].join('|')}`;
  return {
    key, missionType: 'bus', busMarket: b.market || '', stageCount: b.stageCount, stageCurrent: b.stageCurrent,
    from: b.from, to: b.to, nextStop: b.nextStop, fromId: b.fromId, toId: b.toId,
    lineNumber: b.lineNumber, lineName: b.lineName, income: b.income, planned: b.planned
  };
}

// Mission livrée par le jeu, telle quelle (aucun calcul de l’appli, aucun nom inventé).
// Camion : configuration « job » du SDK. Car : configuration « bus_job ».
const str = v => (typeof v === 'string' && v.trim()) ? v.trim() : null;
const numv = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;
function gameMission(s) {
  if (!s) return null;
  const navKm = numv(s.navDistance) != null && s.navDistance > 0 ? s.navDistance / 1000 : null;
  const navMin = numv(s.navTime) != null && s.navTime > 0 ? s.navTime / 60 : null;
  if (s.job) {
    const j = s.job, planned = numv(j['planned_distance.km']);
    const deadline = numv(j['delivery.time']);
    // Nom exact du SDK : « cargo.loaded » (scssdk_telemetry_common_configs.h) ; l’ancienne lecture « is.cargo.loaded » reste acceptée.
    const loadedAttr = typeof j['cargo.loaded'] === 'boolean' ? j['cargo.loaded'] : j['is.cargo.loaded'];
    const loaded = typeof loadedAttr === 'boolean' ? loadedAttr : !!s.trailerConnected;
    return {
      type: 'truck',
      from: str(j['source.city']), fromCompany: str(j['source.company']),
      to: str(j['destination.city']), toCompany: str(j['destination.company']),
      cargo: str(j.cargo), mass: numv(j['cargo.mass']), units: numv(j['cargo.unit.count']),
      income: numv(j.income), market: str(j['job.market']), special: isSpecialJob(j),
      planned, remainingKm: navKm, remainingMin: navMin,
      // Avancement d’après le jeu : distance prévue de la mission et distance GPS restante.
      progress: planned > 0 && navKm != null ? Math.max(0, Math.min(1, 1 - navKm / planned)) : null,
      deadline, timeLeft: deadline != null && numv(s.gameTime) != null ? deadline - s.gameTime : null,
      loaded, cargoDamage: numv(s.cargoDamage)
    };
  }
  const b = coach.parseBusJob(s.busJob);
  if (!b) return null;
  return {
    type: 'bus',
    from: b.from, to: b.to, nextStop: b.nextStop, lineNumber: b.lineNumber, lineName: b.lineName,
    stageCount: b.stageCount, stageCurrent: b.stageCurrent, income: b.income || null,
    planned: b.planned || null, remainingKm: navKm, remainingMin: navMin,
    passengers: b.passengers, capacity: b.capacity
  };
}

// Convoi exceptionnel : attribut « is.special.job » du SDK (transport spécial). Rien d’autre n’est deviné.
function isSpecialJob(j) { return !!j && j['is.special.job'] === true; }

// Mission « car_job » (ATS, SDK : configuration car_job, évènements car_job.delivered / car_job.cancelled).
// Le plugin la transmet telle quelle dans un message « config » : seuls les attributs documentés sont lus.
function carJobMission(c) {
  if (!c || typeof c !== 'object' || !Object.keys(c).length) return null;
  return {
    key: `car_job|${c['source.city'] || ''}|${c['destination.city'] || ''}|${c.cargo || ''}|${c.income || ''}`,
    missionType: 'car_job', from: str(c['source.city']), fromCompany: str(c['source.company']),
    to: str(c['destination.city']), toCompany: str(c['destination.company']),
    cargo: str(c.cargo), units: numv(c['cargo.unit.count']), income: numv(c.income), planned: numv(c['planned_distance.km']) || 0,
    market: str(c['car_job.market']), fromId: str(c['source.city.id']), toId: str(c['destination.city.id'])
  };
}

// Garde au plus `max` points (les coupures `null` sont conservées)
function downsample(pts, max) {
  if (pts.length <= max) return pts;
  const step = pts.length / max, out = [];
  for (let i = 0; i < pts.length; i += step) {
    const k = Math.floor(i);
    if (pts[k] === null) { if (out[out.length - 1] !== null) out.push(null); continue; }
    out.push(pts[k]);
  }
  const last = pts[pts.length - 1];
  if (last && out[out.length - 1] !== last) out.push(last);
  return out;
}

function today() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

class Telemetry extends EventEmitter {
  constructor(dataDir, getSettings) {
    super();
    this.file = path.join(dataDir, 'donnees.json');
    this.getSettings = getSettings;
    this.data = this.load();
    this.live = null;         // dernier état reçu du plugin
    this.g = null;            // force G lissée { lat, lon, total }
    this.joltArmed = true;
    this.lastPacket = 0;
    this.lastOdo = null;
    this.lastFuel = null;
    this.current = null;      // mission en cours
    this.session = { loaded: 0, empty: 0, start: Date.now() };
    this.lastEvent = null;
    this.dirty = false;
    this.trail = [];          // tracé de la session : [x, z, chargé 1/0] ou null (coupure)
    this.trailGame = null;
  }

  load() {
    const empty = { totals: { loaded: 0, empty: 0, real: 0, race: 0, deliveries: 0, cancelled: 0, revenue: 0, fuelUsed: 0, fuelAdded: 0, fines: 0, finesAmount: 0, expenses: 0, money: {} }, days: {}, jobs: [] };
    try {
      const d = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      return { ...empty, ...d, totals: { ...empty.totals, ...(d.totals || {}) } };
    } catch { return empty; }
  }

  save() {
    if (!this.dirty) return;
    try {
      fs.mkdirSync(path.dirname(this.file), { recursive: true });
      fs.writeFileSync(this.file + '.tmp', JSON.stringify(this.data));
      fs.renameSync(this.file + '.tmp', this.file);
      this.dirty = false;
    } catch (e) { console.error('Sauvegarde impossible :', e.message); }
  }

  start() {
    this.sock = dgram.createSocket({ type: 'udp4', reuseAddr: true });
    this.sock.on('message', (buf) => {
      let msg;
      try { msg = JSON.parse(buf.toString('utf8')); } catch { return; }
      this.lastPacket = Date.now();
      if (msg.type === 'state') this.onState(msg);
      else if (msg.type === 'gameplay') this.onGameplay(msg);
      else if (msg.type === 'config' && typeof msg.id === 'string') {
        (this.configs ||= {})[msg.id] = msg.data; // diagnostic
        if (msg.id === 'car_job') this.carJob = msg.data && typeof msg.data === 'object' ? msg.data : null;
      }
      else if (msg.type === 'shutdown') { this.live = null; this.lastOdo = null; this.lastFuel = null; this.lastTruck = null; this.lastFuelGame = null; this.carJob = null; }
    });
    this.sock.on('error', (e) => { this.socketError = e.message; });
    this.sock.bind(PORT, '127.0.0.1');
    this.saveTimer = setInterval(() => this.save(), 10000);
  }

  stop() {
    clearInterval(this.saveTimer);
    this.finishJob('interrompue', null, true);
    this.save();
    try { this.sock.close(); } catch {}
  }

  vehicleType(live = this.live, connected = Date.now() - this.lastPacket < 3000) {
    const savedType = this.getSettings().vehicleType;
    if (!connected || !live) return savedType;
    // Car reconnu dès qu'on monte à bord (modèle du véhicule), avec ou sans service en cours.
    if (live.busJob || this.isCoach(live)) return 'car';
    return savedType === 'car' ? 'car' : 'camion';
  }

  isCoach(live = this.live) {
    return !!(live && coach.isCoachVehicle(live.truck, this.getSettings().coachVehicles || []));
  }

  thresholds(live = this.live, connected = Date.now() - this.lastPacket < 3000) {
    const s = this.getSettings();
    return { limit: this.vehicleType(live, connected) === 'car' ? s.limitCar : s.limitTruck, pct: s.racePct };
  }

  // ---------------------------------------------------------------- état reçu
  onState(s) {
    // Une livraison camion en cours prime : le jeu peut laisser l’ancienne configuration bus_job
    // remplie après un service car. On l’ignore alors, sinon l’ancien service s’afficherait à la place.
    if (s.job && s.busJob) s.busJob = null;
    this.live = s;
    const kmh = s.speed * 3.6;
    const now = Date.now();
    // Horloge : le jeu ne donne que les minutes ; on note quand la minute change pour estimer les secondes.
    if (s.gameTime !== this.clockMinute) { this.clockMinute = s.gameTime; this.clockAt = now; }
    // Véhicule : distance depuis la montée à bord, et apprentissage des cars vus en service.
    const vehicleId = s.truck && (s.truck.id || `${s.truck.brand || ''} ${s.truck.name || ''}`.trim());
    if (vehicleId !== this.vehicleId) { this.vehicleId = vehicleId; this.boardedOdo = Number.isFinite(s.odometer) ? s.odometer : null; }
    if (s.busJob && s.truck && typeof s.truck.id === 'string' && s.truck.id && !(this.getSettings().coachVehicles || []).includes(s.truck.id)
        && !coach.isCoachVehicle(s.truck)) this.emit('coachVehicle', s.truck.id);
    // Un véhicule mémorisé comme car par erreur (ancien bus_job resté rempli) qui tire une remorque est un camion.
    if (s.job && s.trailerConnected && s.truck && typeof s.truck.id === 'string' && (this.getSettings().coachVehicles || []).includes(s.truck.id))
      this.emit('notCoachVehicle', s.truck.id);

    // bus_job fournit les étapes d’autocar ; job fournit les livraisons camion.
    const activeMission = busMission(s.busJob) || (s.job ? {
      key: `${s.job['source.city']}|${s.job['destination.city']}|${s.job['cargo']}|${s.job['income']}`,
      missionType: 'truck',
      from: s.job['source.city'], fromCompany: s.job['source.company'],
      to: s.job['destination.city'], toCompany: s.job['destination.company'],
      cargo: s.job.cargo, mass: s.job['cargo.mass'] || 0, income: s.job.income || 0,
      planned: s.job['planned_distance.km'] || 0,
      units: numv(s.job['cargo.unit.count']), market: str(s.job['job.market']), special: isSpecialJob(s.job),
      fromId: s.job['source.city.id'] || null, toId: s.job['destination.city.id'] || null
    } : carJobMission(this.carJob));
    const jobKey = activeMission ? activeMission.key : null;
    if (!jobKey) this.finishedKey = null;
    if (jobKey && jobKey !== this.finishedKey && (!this.current || this.current.key !== jobKey)) {
      if (this.current) this.finishJob('interrompue');
      this.current = {
        key: jobKey, started: Date.now(),
        ...activeMission,
        loaded: 0, empty: 0, over: 0, maxSpeed: 0,
        fuelUsed: 0, fuelAdded: 0, fuelStops: [], expenses: 0, expenseItems: [],
        truck: s.truck ? `${s.truck.brand || ''} ${s.truck.name || ''}`.trim() : '',
        game: gameKey(s.game),
        path: [],
        // Feuille de route : points de passage (départ, arrêts desservis, arrivée ou abandon)
        stops: [{ kind: 'départ', name: activeMission.from || null, company: activeMission.fromCompany || null, at: Date.now(), km: 0 }]
      };
    } else if (jobKey && this.current && this.current.key === jobKey && activeMission.missionType === 'bus') {
      // Le car est passé à l’étape suivante : l’arrêt visé jusqu’ici vient d’être desservi.
      if (activeMission.stageCurrent > (this.current.stageCurrent || 0)) this.markStop('arrêt', this.current.nextStop);
      this.current.nextStop = activeMission.nextStop;
      this.current.stageCurrent = activeMission.stageCurrent;
      this.current.stageCount = activeMission.stageCount;
    } else if (!jobKey && this.current && !this.pendingFinish) {
      // Ancienne version du jeu sans évènement de livraison : on clôture quand la mission disparaît
      this.pendingFinish = setTimeout(() => {
        this.pendingFinish = null;
        if (this.current && !(this.live && (this.live.job || this.live.busJob)) && !carJobMission(this.carJob)) this.finishJob('terminée');
      }, this.current.missionType === 'bus' ? BUS_JOB_COMPLETION_GRACE_MS : 2000);
    }

    // Kilomètres
    if (this.lastOdo === null || s.paused) { this.lastOdo = s.odometer; }
    else {
      const d = s.odometer - this.lastOdo;
      this.lastOdo = s.odometer;
      if (d > 0 && d < MAX_TICK_KM) {
        // Car : les km en service (passagers à bord) comptent comme « chargés ».
        const loaded = !!(s.job && s.trailerConnected) || !!(this.current && this.current.missionType === 'bus' && s.busJob);
        const k = loaded ? 'loaded' : 'empty';
        this.data.totals[k] += d;
        this.session[k] += d;
        const day = (this.data.days[today()] ||= { loaded: 0, empty: 0 });
        day[k] += d;
        if (this.current) {
          this.current[k] += d;
          if (kmh > this.thresholds().limit) this.current.over += d;
          this.current.maxSpeed = Math.max(this.current.maxSpeed, kmh);
        } else {
          this.data.totals.real += d; // hors mission : roulage normal
        }
        this.dirty = true;
      }
    }

    this.trackG(s);
    this.recordTrail(s);

    // Les niveaux reçus du jeu donnent le volume, mais pas le prix du plein.
    const fuel = Number.isFinite(s.fuel) && s.fuel >= 0 ? s.fuel : null;
    const truckName = s.truck ? `${s.truck.brand || ''} ${s.truck.name || ''}`.trim() : '';
    const fuelGame = gameKey(s.game);
    if (fuel !== null && this.lastFuel !== null && truckName === this.lastTruck && fuelGame === this.lastFuelGame) {
      const delta = fuel - this.lastFuel;
      if (delta < 0 && -delta < 5) {
        this.data.totals.fuelUsed += -delta;
        if (this.current) this.current.fuelUsed += -delta;
        this.dirty = true;
      } else if (delta > 0.05 && !s.paused && kmh < 5) {
        this.data.totals.fuelAdded += delta;
        if (this.current) {
          this.current.fuelAdded += delta;
          const now = Date.now();
          const stop = this.current.fuelStops[this.current.fuelStops.length - 1];
          if (stop && now - stop.at < 120000) {
            stop.liters += delta;
            stop.at = now;
          } else this.current.fuelStops.push({ at: now, liters: delta });
        }
        this.dirty = true;
      }
    }
    this.lastFuel = fuel;
    this.lastTruck = truckName;
    this.lastFuelGame = fuelGame;
  }

  // Tracé pour la carte (position monde x / z, en mètres)
  recordTrail(s) {
    const x = s.x, z = s.z;
    if (s.paused || !Number.isFinite(x) || !Number.isFinite(z)) return;
    const g = gameKey(s.game);
    if (this.trailGame !== g) { this.trail = []; this.trailGame = g; }
    const loaded = (s.job && s.trailerConnected) || s.busJob ? 1 : 0;
    const add = (list, step) => {
      const p = [Math.round(x), Math.round(z), loaded];
      const tail = list[list.length - 1];
      if (!tail) { list.push(p); return; }          // liste vide (ou juste après une coupure)
      const d = Math.hypot(x - tail[0], z - tail[1]);
      if (d > TRAIL_JUMP) list.push(null, p);       // saut : on coupe le trait
      else if (d >= step || tail[2] !== loaded) list.push(p);
    };
    add(this.trail, TRAIL_STEP);
    if (this.trail.length > TRAIL_MAX) this.trail.splice(0, this.trail.length - TRAIL_MAX);
    if (this.current && this.current.path && this.current.game === g) add(this.current.path, JOB_STEP);
  }

  mapHistory() {
    const snap = this.snapshot();
    return {
      game: this.trailGame, trail: this.trail,
      current: this.current ? { path: this.current.path, from: this.current.from, to: this.current.to, toId: this.current.toId, fromId: this.current.fromId, game: this.current.game } : null,
      jobs: this.data.jobs.filter(j => j.path && j.path.length > 1).slice(0, 40)
        .map(j => ({ from: j.from, to: j.to, game: j.game, status: j.status, ended: j.ended, distance: j.distance, mode: j.mode, path: j.path })),
      live: snap.live
    };
  }

  onGameplay(e) {
    this.lastEvent = { id: e.id, at: Date.now(), data: e.data };
    const t = this.data.totals;
    if (e.id === 'job.delivered' || e.id === 'car_job.delivered' || e.id === 'bus_job.completed') this.finishJob('livrée', e.data);
    else if (e.id === 'job.cancelled' || e.id === 'car_job.cancelled' || e.id === 'bus_job.cancelled') {
      this.recordExpense('annulation', e.data && e.data['cancel.penalty']);
      this.finishJob('annulée', e.data);
    } else if (e.id === 'player.fined') {
      const amount = e.data && e.data['fine.amount'];
      t.fines++; t.finesAmount += Number.isFinite(amount) ? amount : 0;
      const pos = k => (this.live && Number.isFinite(this.live[k]) ? Math.round(this.live[k] * 10) / 10 : null);   // ville la plus proche (Dépenses)
      this.recordExpense('amende', amount, { offence: e.data && typeof e.data['fine.offence'] === 'string' ? e.data['fine.offence'] : null, x: pos('x'), z: pos('z') });
      this.dirty = true;
    } else if (e.id === 'player.tollgate.paid') this.recordExpense('péage', e.data && e.data['pay.amount']);
    else if (e.id === 'player.use.ferry' || e.id === 'player.use.train') {
      // Trajet du ferry / train : noms de départ et d’arrivée donnés par le jeu (source.name, target.name)
      const d = e.data || {};
      this.recordExpense(e.id === 'player.use.ferry' ? 'ferry' : 'train', d['pay.amount'], { from: str(d['source.name']), to: str(d['target.name']) });
    }
    this.emit('event', this.lastEvent);
  }

  // Argent par jeu (ETS2 en €, ATS en $) : on ne mélange jamais les deux devises
  moneyFor(game) {
    const t = this.data.totals; t.money ||= {};
    const g = game || (this.current && this.current.game) || gameKey(this.live && this.live.game) || 'ets2';
    return (t.money[g] ||= { revenue: 0, expenses: 0 });
  }

  // Dépense reçue du jeu. Hors mission, elle compte dans les totaux mais n’est rattachée à aucune mission.
  recordExpense(type, amount, extra) {
    if (!Number.isFinite(amount) || amount <= 0) return;
    this.data.totals.expenses = (this.data.totals.expenses || 0) + amount;
    this.moneyFor().expenses += amount;
    this.dirty = true;
    if (this.current) {
      this.current.expenses += amount;
      const item = { type, amount, at: Date.now() };
      for (const [k, v] of Object.entries(extra || {})) if (v != null) item[k] = v;
      this.current.expenseItems.push(item);
      this.dirty = true;
    }
  }

  // Force G horizontale (virages, freinages, accélérations) : valeur lissée, pic et à-coups par mission
  trackG(s) {
    const a = Array.isArray(s.accel) && s.accel.length === 3 && s.accel.every(Number.isFinite) ? s.accel : null;
    if (!a) { this.g = null; return; }
    if (s.paused) return;
    const lat = a[0] / G, lon = -a[2] / G; // z pointe vers l’arrière du véhicule
    const p = this.g || { lat, lon };
    const sLat = p.lat + (lat - p.lat) * G_SMOOTH, sLon = p.lon + (lon - p.lon) * G_SMOOTH;
    const total = Math.hypot(sLat, sLon);
    this.g = { lat: sLat, lon: sLon, total };
    const j = this.current;
    if (!j || Math.abs(s.speed) < 0.5) return; // à l’arrêt : secousses de stationnement ignorées
    j.gMax = Math.max(j.gMax || 0, total);
    if (this.joltArmed && total >= JOLT_ON) { j.jolts = (j.jolts || 0) + 1; this.joltArmed = false; this.dirty = true; }
    else if (!this.joltArmed && total < JOLT_OFF) this.joltArmed = true;
  }

  // Point de passage dans la feuille de route de la mission en cours
  markStop(kind, name, company) {
    const j = this.current;
    if (!j) return;
    j.stops ||= [];
    j.stops.push({ kind, name: name || null, company: company || null, at: Date.now(), km: j.loaded + j.empty });
    this.dirty = true;
  }

  finishJob(status, info, silent) {
    const j = this.current;
    if (!j) return;
    const abandoned = status === 'annulée' || status === 'interrompue';
    if (!abandoned) this.markStop('arrivée', j.to, j.toCompany);
    else this.markStop('abandon', j.missionType === 'bus' ? j.nextStop : j.to);
    clearTimeout(this.pendingFinish);
    this.pendingFinish = null;
    this.current = null;
    this.finishedKey = j.key; // évite de recompter la même mission si le jeu la renvoie juste après la livraison
    const dist = j.loaded + j.empty;
    const overPct = dist > 0 ? (j.over / dist) * 100 : 0;
    const race = overPct > this.thresholds().pct;
    const t = this.data.totals;
    t[race ? 'race' : 'real'] += dist;
    if (status === 'livrée') { const rev = (info && info.revenue) || j.income || 0; t.deliveries++; t.revenue += rev; this.moneyFor(j.game).revenue += rev; }
    if (status === 'annulée') t.cancelled++;
    const entry = {
      ...j, key: undefined, path: downsample(j.path || [], JOB_PATH_MAX), status, ended: Date.now(), distance: dist, overPct, mode: race ? 'course' : 'réel',
      revenue: info && info.revenue != null ? info.revenue : (status === 'livrée' ? j.income : 0),
      damage: info && info['cargo.damage'] != null ? info['cargo.damage'] : (this.live ? this.live.cargoDamage : 0),
      gameDistance: info && info['distance.km'] != null ? info['distance.km'] : null,
      fuelUsed: j.fuelUsed, fuelAdded: j.fuelAdded, fuelStops: j.fuelStops,
      expenses: j.expenses, expenseItems: j.expenseItems,
      abandoned,
      stops: j.stops || []
    };
    this.data.jobs.unshift(entry);
    this.data.jobs = this.data.jobs.slice(0, 300);
    this.dirty = true;
    this.save();
    if (!silent) this.emit('job', entry);
  }

  // ---------------------------------------------------------------- pour l'interface
  // Journal complet pour la Feuille de route (calendrier et rapports) : lecture seule, copie sans les tracés GPS.
  journal() {
    const jobs = this.data.jobs.slice(0, 300).map(j => { const c = { ...j }; delete c.path; return c; });
    return { days: { ...this.data.days }, jobs };
  }

  snapshot() {
    const connected = Date.now() - this.lastPacket < 3000;
    const s = connected ? this.live : null;
    const vehicleType = this.vehicleType(s, connected);
    const th = this.thresholds(s, connected);
    let job = null;
    if (this.current) {
      const dist = this.current.loaded + this.current.empty;
      const overPct = dist > 0 ? (this.current.over / dist) * 100 : 0;
      job = { ...this.current, key: undefined, path: undefined, distance: dist, overPct, mode: overPct > th.pct ? 'course' : 'réel' };
    }
    // Mission telle que le jeu la décrit en ce moment ; les compteurs de l’appli ne s’y ajoutent
    // que si l’appli suit bien cette même mission.
    const mission = gameMission(s);
    if (mission && job) {
      const key = (busMission(s.busJob) || {}).key || (s.job ? `${s.job['source.city']}|${s.job['destination.city']}|${s.job['cargo']}|${s.job['income']}` : null);
      mission.tracked = !!(this.current && key && this.current.key === key);
    }
    let coachInfo = null;
    const scale = s && s.localScale > 0 ? s.localScale : null;
    // Secondes de l’horloge du jeu estimées entre deux minutes (le jeu n’envoie que les minutes)
    const clockSeconds = s && scale && !s.paused && this.clockAt ? Math.min(59, Math.floor((Date.now() - this.clockAt) / 1000 * scale)) : null;
    if (s && vehicleType === 'car') {
      const boardedKm = Number.isFinite(this.boardedOdo) && Number.isFinite(s.odometer) ? Math.max(0, s.odometer - this.boardedOdo) : null;
      coachInfo = coach.describeCoach(s, job, { clockSeconds, boardedKm });
    }
    return {
      connected, socketError: this.socketError || null,
      live: s, job, mission, clockSeconds, thresholds: th, vehicleType, coach: coachInfo, gforce: s ? this.g : null,
      session: this.session,
      totals: this.data.totals,
      today: this.data.days[today()] || { loaded: 0, empty: 0 },
      jobs: this.data.jobs.slice(0, 50).map(j => j.path ? { ...j, path: undefined } : j),
      lastEvent: this.lastEvent
    };
  }
}

module.exports = { Telemetry, PORT, gameMission, carJobMission };
