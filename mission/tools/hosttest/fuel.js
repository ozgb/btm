// Host test of module.wasm under node: the fuel of RefreshMapList on synthetic maps of 210 KB, and the choice of a schema numbered 32 or more.
// Usage: node fuel.js module.wasm
const fs = require('fs');
const mod = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
const BASE = 0x200000, GAME = BASE + 16, HEAP = 0x300000;
const files = new Map();
let mem, heap, ex;
const rd = (a, n) => { let s = ''; while (mem[a + n]) s += String.fromCharCode(mem[a + n++]); return s; };
const dv = () => new DataView(mem.buffer);
function newInstance() {
  const memory = new WebAssembly.Memory({ initial: 160 });
  mem = new Uint8Array(memory.buffer);
  heap = HEAP;
  const table = new WebAssembly.Table({ initial: 497, element: 'anyfunc' });
  const finds = [];
  const imports = {
    env: { memory, __indirect_function_table: table },
    services: {
      SimAlloc: n => { const a = heap; heap += (n + 15) & ~15; return a; },
      SimFree: () => {}, FatalError: p => { throw new Error('FatalError ' + rd(p, 0)); },
      TdfFile_Construct: () => {}, TdfFile_Destruct: () => {}, TdfFile_LoadFile: () => 1, TdfFile_SelectRecord: () => 1,
      TdfFile_SelectRecordAt: () => 0, TdfRecord_GetFieldString: () => 0, Emit: () => {},
    },
    players: { RegisterConditions: () => {}, DeleteConditions: () => {}, NewConditions: () => 1 },
    wind_meteors: { LoadMeteorDefaults: () => {} },
    files: {
      LengthByName: p => (files.get(rd(p, 0).toLowerCase()) || []).length,
      ReadAt: (p, buf, pos, n) => { const f = files.get(rd(p, 0).toLowerCase()); if (!f) return 0; mem.set(f.subarray(pos, pos + n), buf); return buf; },
      FindFirst: (p, rec) => { finds.length = 0; for (const k of files.keys()) if (k.toLowerCase().startsWith('maps\\')) finds.push(k.slice(5)); if (!finds.length) return -1; mem.fill(0, rec, rec + 280); mem.set(Buffer.from(finds[0] + '\0'), rec + 20); finds.cur = 0; return 7; },
      FindNext: (h, rec) => { if (++finds.cur >= finds.length) return -1; mem.fill(0, rec, rec + 280); mem.set(Buffer.from(finds[finds.cur] + '\0'), rec + 20); return 0; },
      FindClose: () => 0,
    },
  };
  ex = new WebAssembly.Instance(mod, imports).exports;
  const w = (g, v) => dv().setUint32(ex[g].value, v, true);
  w('g_blockBase', BASE); w('g_game', GAME);
  return ex;
}
const unit = i => `[UNIT${i}]{\nUnitName=ARMSTUMP;\nPlayer=${i % 4 + 1};\nXPos=${i * 7};\nYPos=0;\nZPos=${i * 13};\nOrdersType=0;\nHealth=100;\n}\n`;
function map(schemas, bytes) {
  let s = '[GlobalHeader]{\nmaxunits=200;\n';
  schemas.forEach((type, n) => {
    s += `[Schema ${n}]{\ntype=${type};\n[specials]{\n[special0]{\nspecialwhat=StartPos1;\nXpos=10;\nZpos=20;\n}\n}\n[units]{\n`;
    for (let i = 0; s.length < bytes * (n + 1) / schemas.length - 40; i++) s += unit(i);
    s += '}\n[features]{\n}\n}\n';
  });
  return Buffer.from(s + '}\n');
}
function put(name, buf) { files.set('maps\\' + name.toLowerCase(), new Uint8Array(buf)); }
let FUEL = 4000000n;
function fuelOf(f) {
  ex.__fuel_set(FUEL); f(); return Number(FUEL - ex.__fuel_get());
}
const nameBuf = s => { const a = heap; heap += 64; mem.set(Buffer.from(s + '\0'), a); return a; };
const results = {};
// 1. fuel of the walk over unusable maps (campaign schemas), none usable
for (const k of [1, 2, 3]) {
  files.clear();
  for (let i = 0; i < k; i++) put(`m${i}.ota`, map(['Easy', 'Medium', 'Hard', 'Easy'], 210000));
  newInstance(); ex.SetMissionType(3);
  console.log(`first_map over ${k} unusable 210 KB map(s): ${fuelOf(() => ex.RefreshMapList(0))} fuel`);
}
FUEL = 40000000n;
// 2. unusable ones, then a usable one (the walk stops there), 210 KB each; the load of the usable one is in the figure
for (const k of [0, 1, 2, 3]) {
  files.clear();
  for (let i = 0; i < k; i++) put(`m${i}.ota`, map(['Easy', 'Medium', 'Hard', 'Easy'], 210000));
  put('m9.ota', map(['Network 1', 'Network 2', 'Network 3', 'Network 4'], 210000));
  newInstance(); ex.SetMissionType(3);
  console.log(`${k} unusable then 1 usable 210 KB map, RefreshMapList incl. the load: ${fuelOf(() => ex.RefreshMapList(0))} fuel`);
}
// 3. a Network schema numbered 40 (41 schemas): found by the module's own reading
files.clear();
const t = Array(40).fill('Easy'); t.push('Network 1');
put('big.ota', map(t, 8000));
newInstance(); ex.SetMissionType(3);
let r;
console.log('LoadMissionByName(big) with Network 1 at Schema 40:', fuelOf(() => { r = ex.LoadMissionByName(nameBuf('big')); }), 'fuel, result', r);
