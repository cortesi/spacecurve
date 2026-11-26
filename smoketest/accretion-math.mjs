// Reproducible checks of the viewer's pure math, without a browser or network.
// Run from the repository root: node smoketest/accretion-math.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(new URL('../crates/scurve/assets/accretion-lab.html', import.meta.url), 'utf8');
assert.equal(source.split('__ACCRETION_DATA__').length - 1, 1);
new vm.Script(source.match(/<script>([\s\S]*)<\/script>/)[1]);
const math = vm.runInNewContext(source.slice(source.indexOf('const AccretionMath ='), source.indexOf('  const DATA =')) + '\nAccretionMath;');
const close = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-11, `${actual} != ${expected}`);

const counts = Array(256).fill(1);
close(math.entropy(counts, 256), 8);
counts.fill(0); counts[42] = 1000;
close(math.entropy(counts, 1000), 0);
counts.fill(0); counts[0] = counts[1] = 1;
close(math.entropy(counts, 2), 1);
counts.fill(0); counts.fill(1, 0, 137);
close(math.entropy(counts, 137), Math.log2(137));
assert.equal(math.autoBlockSize(100, 32768), 256);
assert.equal(math.autoBlockSize(2 ** 30, 32768), 32768);
assert.deepEqual(Array.from(math.mapSignal([0, 0, 8, 0, 0], 2)), [0, 8]);
assert.deepEqual(Array.from(math.mapSignal([0, 8], 5)), [0, 0, 0, 8, 8]);

// No bin may disappear, even for nondivisible upsampling or max aggregation.
for (let bins = 1; bins <= 35; bins++) {
  for (let voxels = 1; voxels <= 29; voxels++) {
    for (let hot = 0; hot < bins; hot++) {
      const values = Array(bins).fill(0); values[hot] = 8;
      const mapped = math.mapSignal(values, voxels);
      assert.ok(mapped.includes(8), `${bins} bins / ${voxels} voxels dropped bin ${hot}`);
      if (bins > voxels) assert.equal(mapped.filter(x => x === 8).length, 1);
    }
  }
}
assert.deepEqual(Array.from(math.categories([0, 8, 8, 0, 7], 5.5).ids), [0, 1, 1, 0, 2]);
for (const [side, hot] of [[16, 111], [32, 971]]) {
  assert.equal(math.rankSignal({kind:'iid'}, side ** 3).filter(x => x >= 5.5).length, hot);
}

// The browser fixture has four 256-block bursts and a 137-byte uniform tail.
const isHot = block => [8, 22, 36, 50].some(start => block / 64 >= start && block / 64 < start + 4);
const blocks = Array.from({length:4096}, (_, block) => isHot(block) ? 8 : 0);
blocks.push(Math.log2(137));
assert.equal(math.mapSignal(blocks, 32768).filter(x => x >= 5.5).length, 8197);
const small = Array.from({length:16384}, (_, block) => isHot(Math.floor(block / 4)) ? 6 : 0);
small.push(6, 6, Math.log2(9));
assert.equal(math.mapSignal(small, 4096).filter(x => x >= 5.5).length, 1028);

const toy = {side:3, points:[[1,1,1]]};
for (let z = 0; z < 3; z++) for (let y = 0; y < 3; y++) for (let x = 0; x < 3; x++) {
  if (x !== 1 || y !== 1 || z !== 1) toy.points.push([x,y,z]);
}
const centered = math.analyze(toy, Array(27).fill(8), 1, false, 5.5);
assert.equal(centered.mean_radius, 0);
assert.equal(centered.centroid_offset, 0);
assert.equal(centered.components, 1);
const two = math.analyze(toy, Array(27).fill(8), 2, false, 5.5);
close(two.mean_radius, 0.5);
assert.equal(two.components, 2);

// Cross-language check: every-prefix JS statistics agree with Rust's export.
const report = readFileSync(new URL('../docs/accretion/index.html', import.meta.url), 'utf8');
const data = JSON.parse(report.match(/  const DATA = (.*);\n/)[1]);
for (const curve of data.curves.filter(c => c.points?.length)) {
  const radial = math.radialProgression(curve);
  close(radial.excess, curve.metrics.prefix_radius_excess);
  for (let rank = 1; rank < radial.mean.length; rank++) {
    assert.ok(radial.mean[rank] + 1e-11 >= radial.ideal[rank]);
  }
  close(radial.mean.at(-1), radial.ideal.at(-1));
}
const indices = Array.from(math.radialDrawingIndices([0, 0.4, 0.1, 0.8, 0.5], 1));
assert.deepEqual(indices, [1, 2, 3, 4]);
assert.ok(math.metricIncluded('interval_eval_65536_bbox_mean', 'overview'));
assert.ok(!math.metricIncluded('interval_train_16_diameter_max', 'overview'));
console.log('Accretion viewer math passed: entropy, complete bin mapping, peak aggregation, iid control, geometry, radial cross-checks, and metric filters.');
