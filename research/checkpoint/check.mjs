// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync as read } from 'node:fs'

const base = 'target/checkpoint'
const study = 'research/checkpoint'
const json = path => JSON.parse(read(path))
const sha = path => '0x' + createHash('sha256').update(read(path)).digest('hex')
const source = process.env.RUN_DIR + '/signed.json'
const run = json(source).run
const evidence = json(base + '/evidence.json')
const costs = json(base + '/costs.json')
const pins = json(study + '/hashes.json')
assert.equal(evidence.signed_sha256, sha(source))
assert.equal(costs.signed_sha256, evidence.signed_sha256)
assert.equal(evidence.compiler, read(study + '/compiler.rev', 'utf8').trim())
assert.equal(evidence.sdk, read('research/admission/sdk.rev', 'utf8').trim())
assert.deepEqual(evidence.programs.map(p => p.program), ['index-state-type', 'info-type', 'unique'])
const modes = ['developer', 'architect']
for (const [i, p] of evidence.programs.entries()) {
  const id = p.program
  const dir = base + '/' + id + '-files/'
  const native = [2, 3, 5][i]
  assert.equal(p.elf_sha256, pins[native])
  assert.equal(p.elf_sha256, sha(base + '/' + id + '.elf'))
  assert.equal(p.elf_bytes, costs.programs[native].elf_bytes)
  assert.equal(p.source_sha256, sha(i === 2 ? study + '/unique/main.cell' : 'src/' + id + '.cell'))
  for (const file of ['ordinary', 'metadata']) {
    const meta = json(dir + file + '.json')
    assert.deepEqual(meta.actions[0].effects, p.effects)
    assert.ok(p.effects.context_reads.length > 0)
    const plan = meta.runtime.proof_plan
    assert.deepEqual(plan, json(dir + 'metadata.json').runtime.proof_plan)
    assert.ok(plan.length === p.proof_records && plan.length > 0)
    for (const item of plan) assert.ok(item.on_chain_checked && item.codegen_coverage_status === 'covered')
  }
  for (const mode of modes) {
    const sdk = await import('../../' + dir + mode + '-sdk/src/index.ts')
    assert.deepEqual(sdk.entryWitnessContracts.entries, [{ kind: 'action', name: 'verify', params: [] }])
    assert.equal(sdk.encodeEntryWitness('action', 'verify', []).length, 0)
    assert.throws(() => sdk.encodeEntryWitness('lock', 'verify', []))
  }
}
assert.equal(evidence.steps.length, 8)
const combinations = new Set()
const observed = new Map()
for (const row of evidence.steps) {
  const name = row.deployment
  const trial = run.trials[name]
  const cost = costs.trials[name]
  const ids = cost.issue.groups.map(g => g.program)
  assert.deepEqual(ids, trial.updated.tx.cell_deps.slice(1).map(d => Number(d.out_point.index)))
  assert.ok([0, 2].includes(ids[0]) && [1, 3].includes(ids[1]) && [4, 5].includes(ids[2]))
  combinations.add(ids.join(','))
  const active = ids.filter(i => [2, 3, 5].includes(i)).length
  for (const g of cost.issue.groups) {
    if (observed.has(g.program)) assert.deepEqual(g, observed.get(g.program))
    observed.set(g.program, g)
  }
  for (const action of ['created', 'updated', 'advanced']) {
    assert.equal(trial[action].status.status, 'committed')
    assert.equal(cost[action].reduce((a, b) => a + b), Number(trial[action].cycles))
  }
  assert.deepEqual(trial.advanced.tx.inputs.map(i => i.previous_output.index), ['0x0', '0x1'])
  assert.equal(trial.advanced.tx.cell_deps.length, 3)
  assert.equal(trial.rejections.length, 7)
  assert.equal(trial.rejections[5].expected_exit, -31)
  assert.equal(row.client_check.matching, true)
  assert.equal(row.client_check.different_height, false)
  assert.equal(row.client_check.different_signed_sha256, row.different_height_proposal.signed_sha256)
  assert.equal(row.tx_hash, trial.updated.tx_hash)
  assert.equal(trial.unbound.status, undefined)
  if (active) assert.equal(row.changed_signed_slot.lock_exit, -31)
  for (const step of [row, row.different_height_proposal]) {
    const entry = trial[step.action]
    assert.equal(step.bytes, 1015)
    assert.deepEqual(step.witness_lengths, [85, 0, 4])
    assert.deepEqual(entry.tx.witnesses.slice(1), ['0x', '0xcbff007e'])
    assert.equal(entry.tx.outputs_data[1] === entry.tx.outputs_data[2], step.action === 'updated')
    for (const mode of modes) {
      const result = step[mode]
      assert.equal(result.admitted, active > 0)
      if (!active) continue
      assert.equal(result.groups.length, active)
      assert.equal(result.assurance, mode === 'developer' ? 'compiled-source' : 'independent')
      for (const g of result.groups) assert.equal(g.execution, 'not-executed')
      const request = json(base + '/' + name + '-' + step.action + '-' + mode + '.json')
      const slots = request.transaction.witnesses
      assert.equal(slots[0].lock_bytes, '0x' + entry.tx.witnesses[0].slice(-130))
      assert.deepEqual(slots.slice(1).map(s => s.raw.bytes), entry.tx.witnesses.slice(1))
    }
  }
}
assert.equal(combinations.size, 8)
assert.equal(observed.size, 6)
console.log('Verified eight combinations, 24 committed transitions, 56 refusals and eight signed counterexamples.')
