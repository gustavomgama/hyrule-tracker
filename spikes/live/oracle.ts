import { findProcesses, initMemoryAccess, openProcess } from '../../src/main/procmem.js';
import { PlayerReader } from '../../src/gamedata/player.js';

const args = process.argv.slice(2);
const pids: number[] = [];
for (let i = 0; i < args.length; i++) if (args[i] === '--pid') pids.push(Number(args[++i]));
if (!pids.length) pids.push(...(await findProcesses('Longshot.exe')));

if (!(await initMemoryAccess())) {
  console.log('stage unavailable');
  process.exit(2);
}

const fix = (v: number, digits: number) => (v + 0).toFixed(digits);

for (const pid of pids) {
  const mem = openProcess(pid);
  const reader = new PlayerReader(mem, () => mem.regions());
  let player = reader.read();
  for (let n = 0; n < 200 && !player && reader.stage === 'scanning'; n++) player = reader.read();
  if (!player) {
    console.log(`pid ${pid}`);
    console.log(`stage ${reader.stage}`);
    mem.close();
    continue;
  }
  console.log(`pid ${pid}`);
  console.log('stage ok');
  console.log(`pos ${fix(player.pos.x, 2)} ${fix(player.pos.y, 2)} ${fix(player.pos.z, 2)} ${fix(player.pos.yaw, 1)}`);
  console.log(`scene ${player.scene ?? '-'}`);
  mem.close();
  process.exit(0);
}
process.exit(1);
