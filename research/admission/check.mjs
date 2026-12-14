// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync as read} from 'node:fs'
import {createHash} from 'node:crypto'

const json = path => JSON.parse(read(path))
const sha = path => '0x' + createHash('sha256').update(read(path)).digest('hex')
const lab = 'research/admission'
const base = 'target/admission-review'
const saved = json(lab + '/evidence.json')
const archive = json('docs/signed.json')
const published = json('docs/inventory.json')
const only = process.argv.includes('--records-only')
assert.equal(saved.checked_bytes_sha256,sha('src/checked.cell'))
assert.equal(saved.compiler,read('compiler.rev','utf8').trim())
assert.equal(saved.signed_sha256,sha('docs/signed.json'))
for (const field of ['compiler','sdk']) assert.equal(saved[field],read(lab + '/' + field + '.rev','utf8').trim())
assert.equal(saved.programs.length,2)
assert.equal(saved.steps.length,8)
assert.equal(new Set(saved.steps.map(r => r.deployment + '-' + r.action)).size,8)
if (!only) assert.deepEqual(json(base + '/evidence.json'),saved)
for (const [i,record] of saved.programs.entries()) {
  const id=record.program
  assert.equal(id,published[i].program)
  assert.equal(record.source_sha256,sha('src/' + id + '.cell'))
  assert.equal(record.elf_sha256,'0x'+published[i].elf_sha256)
  assert.equal(record.elf_bytes,published[i].elf_bytes)
  if (only) continue
  assert.equal(sha(base + '/' + id + '.elf'),record.elf_sha256)
  const dir=base+'/'+id+'-files/'
  const ordinary=json(dir+'ordinary.json')
  const independent=json(dir+'metadata.json')
  assert.deepEqual(ordinary.runtime.proof_plan,independent.runtime.proof_plan)
  assert.equal(record.proof_records,independent.runtime.proof_plan.length)
  for (const item of independent.runtime.proof_plan) assert(item.on_chain_checked && item.codegen_coverage_status==='covered')
  for (const mode of ['developer','architect']) {
    const sdk=await import('../../'+dir+mode+'-sdk/src/index.ts')
    assert.deepEqual(sdk.entryWitnessContracts.entries,[{kind:'action',name:'verify',params:[]}])
    assert.equal(sdk.encodeEntryWitness('action','verify',[]).length,0)
    assert.throws(()=>sdk.encodeEntryWitness('lock','verify',[]))
  }
}
for (const row of saved.steps) {
  const trial=archive.run.trials[row.deployment]
  const entry=trial[row.action]
  const created=row.action==='created'
  assert.equal(entry.tx_hash,row.tx_hash)
  assert.equal(entry.status.status,'committed')
  assert.equal(row.bytes,created?735:787)
  assert.deepEqual(row.witness_lengths,created?[85,4]:[85,0,4])
  assert.deepEqual(entry.tx.witnesses.slice(1),created?['0xcbff007e']:['0x','0xcbff007e'])
  const active=row.deployment==='rust'?0:row.deployment==='cellscript'?2:1
  for (const mode of ['developer','architect']) {
    const result=row[mode]
    assert.equal(result.admitted,active>0)
    if (!active) continue
    assert.equal(result.assurance,mode==='developer'?'compiled-source':'independent')
    assert.equal(result.groups.length,active)
    assert.equal(result.fee,100000000)
    for (const g of result.groups) assert.equal(g.execution,'not-executed')
    assert.equal(row.changed_signed_slot.lock_exit,-31)
    assert.equal(trial.rejections[created?1:5].expected_exit,-31)
    if (only) continue
    const data=json(base+'/'+row.deployment+'-'+row.action+'-'+mode+'.json')
    const slots=data.transaction.witnesses
    assert.deepEqual(slots.slice(1).map(x=>x.raw.bytes),entry.tx.witnesses.slice(1))
    assert.equal('0x'+entry.tx.witnesses[0].slice(-130),slots[0].lock_bytes)
  }
}
console.log('Checked two Type artifacts and eight signed records, including two external-only transactions.')
