// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const [base, current] = process.argv.slice(2)
const read = path => readFileSync(path, 'utf8')
function load(dir, path) {
  const ledger = JSON.parse(read(dir + '/evidence.json'))
  const bytes = readFileSync(path)
  const receipt = JSON.parse(bytes)
  assert.equal(ledger.compiler, read(dir + '/compiler.rev').trim())
  assert.equal(ledger.sdk, read(base + '/sdk.rev').trim())
  assert.equal(ledger.signed_sha256, '0x' + createHash('sha256').update(bytes).digest('hex'))
  assert.equal(receipt.revision, read('node/ckb.rev').trim())
  const deployment = receipt.run.deployment.tx_hash
  assert.match(deployment, /^0x[0-9a-f]{64}$/)
  assert.equal(ledger.programs.length, 2)
  return { ledger, deployment, entries: ledger.programs }
}
const old = load(base, 'docs/signed.json')
const next = load(current, current + '/signed.json')
assert.notEqual(old.deployment, next.deployment)
assert.notEqual(old.ledger.compiler, next.ledger.compiler)

assert.equal(next.entries.length, old.entries.length)
const programs = next.entries.map((entry, i) => {
  const prior = old.entries[i]
  for (const field of ['effects', 'proof_records', 'program', 'source_sha256']) {
    assert.deepEqual(entry[field], prior[field], field)
  }
  assert.ok(entry.proof_records > 0)
  return {name: entry.program, previous_bytes: prior.elf_bytes, current_bytes: entry.elf_bytes,
    delta: entry.elf_bytes - prior.elf_bytes, same_elf: entry.elf_sha256 === prior.elf_sha256,
    proof_records: entry.proof_records}
})
assert.ok(programs.some(p => !p.same_elf))
assert.equal(next.ledger.steps.length, 8)
assert.equal(next.ledger.steps.length, old.ledger.steps.length)
let admitted = 0
for (const [i, step] of next.ledger.steps.entries()) {
  const prior = old.ledger.steps[i]
  for (const key of ['bytes', 'action', 'deployment', 'witness_lengths']) {
    assert.ok(Object.hasOwn(step, key))
    assert.deepEqual(step[key], prior[key], i + '/' + key)
  }
  for (const key of ['tx_hash', 'signed_sha256']) {
    assert.match(step[key], /^0x[0-9a-f]{64}$/)
    assert.notEqual(step[key], prior[key])
  }
  assert.equal(typeof step.developer.admitted, 'boolean')
  assert.equal(step.developer.admitted, step.architect.admitted)
  if (step.developer.admitted) admitted++
  for (const mode of ['developer', 'architect']) {
    for (const key of ['admitted', 'reason', 'assurance', 'fee']) {
      assert.deepEqual(step[mode][key], prior[mode][key], i + '/' + mode + '/' + key)
    }
  }
}
assert.equal(admitted, 6)
console.log(JSON.stringify({programs, transactions: next.ledger.steps.length, admitted_per_mode: admitted,
  outside_admission: next.ledger.steps.length - admitted}, null, 2))
