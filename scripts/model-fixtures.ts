import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import type { CompanionProgress } from '../src/core/companion.js';
import type { PlayLogSummary } from '../src/core/playlog.js';
import type { TotkIslandState } from '../src/shared/types.js';
import type { TotkHistoryEntry } from '../src/core/totk-journal.js';
import type { WorldProgress } from '../src/core/totk-world.js';
import type { AppState, TrackedCategory, UiPrefs, UpdateState } from '../src/shared/types.js';

const companion: CompanionProgress = {
  rupees: 250,
  playSeconds: 3612,
  jumps: null,
  rolls: 12,
  swings: 4300,
  enemies: 42,
  visited: ['KokiriForest', 'HyruleField'],
  maskSales: null,
  minigameScores: { shooting_child: 0, shooting_adult: null, archery_750: 750 },
  trials: [{ id: 'child', label: 'Provação das Pedras Espirituais', done: true, frames: null }],
  rematches: [{ id: 'rematches.0x1234', frames: 2400 }],
  chapters: [{
    id: 'deku',
    title: 'A Grande Árvore Deku',
    stages: [
      { label: 'Acorde na floresta Kokiri', done: true, started: true },
      { label: 'Conquiste a Pedra da Floresta', done: false, started: false },
    ],
  }],
};

const world: WorldProgress = {
  marks: { 'shrine-ukouh': 'done', 'korok-1a2b': 'unknown', 'cave-x': 'found' },
  firstSteps: ['lookout'],
  player: { at: [740, 1250], layer: 'sky' },
};

const history: TotkHistoryEntry[] = [{ at: 1761000000000, counts: { shrine: 12, korok: 30 } }];

const totk: TotkIslandState = {
  status: 'ok',
  slots: ['1', '2'],
  activeSlot: '1',
  pinnedSlot: '2',
  updatedAt: 1761000000000,
  marks: { 'shrine-ukouh': 'done', 'korok-1a2b': 'pending' },
  manual: ['cave-x'],
  position: [275, 913],
  unverifiedFormat: false,
  world,
  history,
};

const playLog: PlayLogSummary = {
  fromMs: 1760000000000,
  toMs: 1761000000000,
  days: {
    '2026-11-28': {
      enemies: 42,
      enemyNames: [{ name: 'Octorok', count: 10 }, { name: '', count: 32 }],
      damage: 17,
      hits: 9,
      songs: [{ name: 'Song_Time', count: 2 }],
      areas: [{ name: 'Campo de Hyrule', seconds: 3600 }, { name: '', seconds: 120 }],
    },
  },
};

const counter: TrackedCategory = {
  id: 'skulltulas',
  label: 'Skulltulas',
  part: 'B',
  countsToward100: true,
  kind: 'counter',
  items: [],
  done: 0,
  total: 0,
  value: null,
  max: 100,
  counterConfidence: 'high',
};

const appState: AppState = {
  status: 'ok',
  totk,
  botw: { status: 'unlinked', slots: [], marks: {}, manual: [] },
  easterEggs: ['eggs.zelda-ocarina'],
  player: {
    source: 'live',
    placeId: 'kokiri',
    mapId: null,
    at: { x: 0.42, y: 0.31 },
    world: { x: 0.5, y: 0.25 },
    yaw: 90,
    pos: { x: 1200.5, y: -80, z: -960.25 },
    scene: 'KokiriForest_Child',
  },
  saveReadError: false,
  message: 'state.matched',
  messageValues: { pieces: 3, dir: 'C:/saves' },
  saveDir: 'C:/Users/player/AppData/Roaming/Longshot/stable/v3.2.0/user/save',
  sourceLabel: 'Longshot',
  companion,
  placements: {
    'chest.forest-01': [
      { hash: 305419896, stage: 'InsideTheDekuTree', era: 'child', x: 10, y: 20, z: 30, item: 'SmallKey', pin: { x: 12.5, y: 44 } },
      { hash: 1234567, era: 'adult' },
    ],
  },
  worldMarkers: {
    'skulltula.kokiri-01': { stage: 'KokiriForest', era: 'child', x: 1, y: 2, z: 3 },
    'skulltula.field-02': { stage: 'HyruleField', x: 4, y: 5, z: 6 },
  },
  atlasStatus: { kokiri: 'done', fuego: 'todo', zora: 'unknown' },
  atlasManual: { kokiri: true },
  atlasLinks: { 'heart.01': 'chest.forest-01' },
  activity: [
    { ms: 1761000000000, source: 'save', area: 'Floresta Kokiri', entries: ['Item_SmallKey'], hearts: 6, pieces: 2, enemies: 12, rupees: 250, screenshot: 'shot-1.png' },
    { ms: 1761000500000, source: 'live', entries: [] },
  ],
  playLog,
  saveImage: 'data:image/png;base64,AAAA',
  slots: [
    { name: 'slot_01', mtimeMs: 1761000000000, area: 'Floresta Kokiri' },
    { name: 'slot_02', mtimeMs: 1760900000000 },
  ],
  profiles: [
    { id: '5A3C9E1F0B7D24680000000000000001', name: 'Zelda', lastSavedMs: 1761000000000 },
    { id: '6B3C9E1F0B7D24680000000000000002', lastSavedMs: 1760800000000 },
  ],
  activeProfile: '5A3C9E1F0B7D24680000000000000001',
  chosenProfile: '5A3C9E1F0B7D24680000000000000001',
  slotMode: 'manual',
  activeSlot: 'slot_01',
  summary: {
    hearts: null,
    maxHeartsPossible: 20,
    heartPiecesHeld: 3,
    tokens: null,
    nextReward: { tokens: 10, reward: 'Bolsa de Bombas' },
    claimable: [{ tokens: 10, reward: 'Bolsa de Bombas' }],
    percent: 61.5,
    doneA: 123,
    totalA: 200,
    area: 'Floresta Kokiri',
    lastSavedMs: 1761000000000,
  },
  categories: [
    {
      id: 'hearts',
      label: 'Pedaços de Coração',
      part: 'A',
      countsToward100: true,
      kind: 'list',
      note: 'Um pedaço por coração',
      hint: 'Seu save tem {pieces} pedaços; {where}',
      hintValues: { pieces: 3, where: 'lago' },
      items: [
        {
          id: 'heart.01',
          number: 1,
          name: 'Pedaço da Árvore Deku',
          chapter: 'deku',
          region: 'Floresta Kokiri',
          requirement: 'Precisa de estilingue',
          details: { stage: 'InsideTheDekuTree' },
          newInRemake: false,
          iconId: 'heart-piece',
          where: 'No topo da árvore, depois do primeiro salto.',
          state: 'yes',
          manual: false,
          done: true,
          confidence: 'confirmed',
          evidence: 'IsGet.HeartPiece_DekuTree',
          justCollected: true,
          logic: { ages: ['child'], region: 'Floresta Kokiri', needs: 'Estilingue', night: false, unsure: false, note: 'Suba pelo tronco', missing: [] },
        },
        {
          id: 'heart.02',
          number: 2,
          name: 'Pedaço do Campo',
          iconId: 'heart-piece',
          state: 'unmapped',
          manual: true,
          done: false,
        },
      ],
      done: 1,
      total: 2,
    },
    counter,
  ],
  lastChanges: {
    atMs: 1761000000000,
    slot: 'slot_01',
    known: [{ key: '0x1234ABCD', name: 'PlayerStatus.CurrentRupee', type: 'u32', old: '200', new: '250', entries: ['rupees'] }],
    unknown: [{ key: 'b64:0x99', type: 'bool', old: 'false', new: 'true' }],
    hiddenNoise: 7,
  },
  snapshots: [{ file: 'snap-1.json', label: 'Antes' }],
  snapshotDiff: { from: 'snap-1.json', to: 'snap-2.json', rows: [{ key: '0x01', type: 'u8', old: '1', new: '2' }] },
  toasts: [{ id: 1, text: 'toast.collected', values: { name: 'Mapa', count: 2 } }],
  devPanel: true,
  version: '2.0.7',
  areaRegions: ['Floresta Kokiri'],
  available: [
    { id: 'skulltula.kokiri-01', categoryId: 'skulltulas', categoryLabel: 'Skulltulas', number: 1, name: 'Skulltula da Árvore', region: 'Floresta Kokiri', ages: ['child'], night: true, unsure: false, here: true, uses: ['Estilingue'], note: 'Suba pelo tronco' },
  ],
  canBeAdult: true,
  identify: [
    { id: 'id-1', categoryLabel: 'Pedaços de Coração', area: 'Floresta Kokiri', flags: ['0x1', '0x2'], pick: 1, candidates: [{ id: 'heart.01', number: 1, name: 'Pedaço 1' }], others: [{ id: 'heart.02', number: 2, name: 'Pedaço 2' }], at: '2026-11-28T20:00:00.000Z' },
  ],
  learnedCount: 4,
  overlay: { visible: true, locked: false, opacity: 0.85, mode: 'map' },
  hotkeys: { toggleOverlay: 'Ctrl+Alt+T', lockOverlay: 'Ctrl+Alt+L', errors: ['hotkey.taken'] },
  live: { status: 'live', detail: 'live.attached', detailValues: { pid: 336 }, using: true },
  changeLog: { enabled: true, dir: 'C:/logs' },
  lan: { enabled: true, port: 3737, urls: ['http://192.168.0.10:3737'], error: false, publicNetworks: ['Rede 2'] },
};

const minimal: AppState = {
  status: 'no-folder',
  easterEggs: [],
  slots: [],
  profiles: [],
  slotMode: 'recent',
  categories: [],
  snapshots: [],
  toasts: [],
  devPanel: false,
  version: '2.0.7',
  areaRegions: [],
  available: [],
  canBeAdult: false,
  identify: [],
  learnedCount: 0,
  overlay: { visible: false, locked: false, opacity: 0.85, mode: 'counters' },
  hotkeys: { toggleOverlay: 'Ctrl+Alt+T', lockOverlay: 'Ctrl+Alt+L', errors: [] },
  live: { status: 'off', using: false },
  changeLog: { enabled: false, dir: '' },
};

const prefs: UiPrefs = {
  hideCollected: true,
  hiddenCategories: ['counter.skulltulas'],
  collapsed: ['hearts'],
  showParts: { B: true, C: false },
};

const update: UpdateState = {
  status: 'available',
  version: '2.1.0',
  percent: 0,
  notes: [
    { title: 'Novo', items: [{ title: 'Atlas', text: 'Mapa com todas as cavernas.' }, { text: 'Correções de leitura.' }] },
    { items: [{ title: 'Corrigido', text: 'Salvamentos longos não travam mais.' }] },
  ],
};

const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'fixtures', 'model');
mkdirSync(out, { recursive: true });
const write = (name: string, value: unknown) => writeFileSync(join(out, name), JSON.stringify(value, null, 2) + '\n');
write('app-state.json', appState);
write('app-state-minimal.json', minimal);
write('tracked-counter.json', counter);
write('ui-prefs.json', prefs);
write('update-state.json', update);
console.log(`wrote 5 fixtures to ${out}`);
