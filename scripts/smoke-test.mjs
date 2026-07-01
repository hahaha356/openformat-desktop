import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'

function parseCsv(text) {
  const rows = []
  let cell = ''
  let row = []
  let inQuotes = false

  for (let index = 0; index < text.length; index += 1) {
    const char = text[index]
    const next = text[index + 1]
    if (char === '"' && inQuotes && next === '"') {
      cell += '"'
      index += 1
    } else if (char === '"') {
      inQuotes = !inQuotes
    } else if (char === ',' && !inQuotes) {
      row.push(cell)
      cell = ''
    } else if ((char === '\n' || char === '\r') && !inQuotes) {
      if (char === '\r' && next === '\n') index += 1
      row.push(cell)
      if (row.some((item) => item.length > 0)) rows.push(row)
      row = []
      cell = ''
    } else {
      cell += char
    }
  }

  row.push(cell)
  if (row.some((item) => item.length > 0)) rows.push(row)
  return rows
}

function csvToJson(text) {
  const rows = parseCsv(text)
  if (rows.length < 2) throw new Error('CSV needs data')
  const headers = rows[0].map((header, index) => header.trim() || `field_${index + 1}`)
  return rows.slice(1).map((row) =>
    Object.fromEntries(headers.map((header, index) => [header, row[index] ?? ''])),
  )
}

function jsonToCsv(data) {
  const headers = Array.from(new Set(data.flatMap((item) => Object.keys(item))))
  const escapeCsv = (value) => {
    const textValue = value === null || value === undefined ? '' : String(value)
    return /[",\r\n]/.test(textValue) ? `"${textValue.replaceAll('"', '""')}"` : textValue
  }
  return [headers.join(','), ...data.map((item) => headers.map((key) => escapeCsv(item[key])).join(','))].join('\n')
}

function csvToTsv(text) {
  return parseCsv(text)
    .map((row) => row.map((cell) => cell.replaceAll('\t', ' ').replaceAll('\r', ' ').replaceAll('\n', ' ')).join('\t'))
    .join('\n')
}

function tsvToCsv(text) {
  const escapeCsv = (value) => /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value
  return text.split(/\r?\n/).filter(Boolean).map((line) => line.split('\t').map(escapeCsv).join(',')).join('\n')
}

function jsonToNdjson(data) {
  return data.map((item) => JSON.stringify(item)).join('\n')
}

function ndjsonToJson(text) {
  return text.split(/\r?\n/).filter(Boolean).map((line) => JSON.parse(line))
}

function srtToVtt(text) {
  return `WEBVTT\n\n${text.replaceAll(',', '.')}`
}

function vttToSrt(text) {
  let counter = 1
  const output = []
  for (const block of text.replaceAll('\r\n', '\n').split('\n\n')) {
    const lines = block.split('\n').map((line) => line.trim()).filter((line) => line && line !== 'WEBVTT' && !line.startsWith('NOTE'))
    if (lines.some((line) => line.includes('-->'))) {
      output.push(String(counter))
      counter += 1
      output.push(...lines.map((line) => line.replaceAll('.', ',')))
      output.push('')
    }
  }
  return output.join('\n')
}

function textDedupeLines(text) {
  return Array.from(new Set(text.split(/\r?\n/))).join('\n')
}

function textSortAsc(text) {
  return text.split(/\r?\n/).sort((left, right) => left.localeCompare(right, 'zh-CN')).join('\n')
}

function slugifyText(text) {
  return text.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '')
}

function jsonToXml(value, name = 'root', indent = 0) {
  const pad = ' '.repeat(indent)
  const tag = name.replace(/[^a-zA-Z0-9_-]/g, '_')
  if (value === null || value === undefined) return `${pad}<${tag} />`
  if (typeof value !== 'object') return `${pad}<${tag}>${String(value)}</${tag}>`
  if (Array.isArray(value)) return value.map((item) => jsonToXml(item, tag, indent)).join('\n')
  const children = Object.entries(value).map(([key, item]) => jsonToXml(item, key, indent + 2)).join('\n')
  return `${pad}<${tag}>\n${children}\n${pad}</${tag}>`
}

const parsed = csvToJson('name,score\nLi,98\n"Wang, A",87')
assert.deepEqual(parsed, [
  { name: 'Li', score: '98' },
  { name: 'Wang, A', score: '87' },
])

assert.equal(jsonToCsv([{ name: 'Li', note: 'a,b' }]), 'name,note\nLi,"a,b"')
assert.equal(csvToTsv('name,score\nLi,98'), 'name\tscore\nLi\t98')
assert.equal(tsvToCsv('name\tnote\nLi\ta,b'), 'name,note\nLi,"a,b"')
assert.equal(jsonToNdjson([{ name: 'Li' }, { name: 'Wang' }]), '{"name":"Li"}\n{"name":"Wang"}')
assert.deepEqual(ndjsonToJson('{"name":"Li"}\n{"name":"Wang"}'), [{ name: 'Li' }, { name: 'Wang' }])
assert.equal(Buffer.from('hello').toString('base64'), 'aGVsbG8=')
assert.equal(Buffer.from('aGVsbG8=', 'base64').toString('utf8'), 'hello')
assert.equal(srtToVtt('1\n00:00:01,000 --> 00:00:02,000\nHi').startsWith('WEBVTT\n\n1\n00:00:01.000'), true)
assert.equal(vttToSrt('WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHi').startsWith('1\n00:00:01,000'), true)
assert.equal(textDedupeLines('b\na\nb'), 'b\na')
assert.equal(textSortAsc('b\na'), 'a\nb')
assert.equal(encodeURIComponent('a b/中文'), 'a%20b%2F%E4%B8%AD%E6%96%87')
assert.equal(decodeURIComponent('a%20b%2F%E4%B8%AD%E6%96%87'), 'a b/中文')
assert.equal(Buffer.from('Hi').toString('hex'), '4869')
assert.equal(Buffer.from('4869', 'hex').toString('utf8'), 'Hi')
assert.equal(slugifyText(' Hello, V1.0 工具! '), 'hello-v1-0')
assert.equal('AbC'.toUpperCase(), 'ABC')
assert.equal('AbC'.toLowerCase(), 'abc')
assert.equal('  a  \n b '.split(/\r?\n/).map((line) => line.trim()).join('\n'), 'a\nb')
assert.equal('a\nb\nc'.split(/\r?\n/).reverse().join('\n'), 'c\nb\na')
assert.equal(jsonToXml({ name: 'Li' }).includes('<name>Li</name>'), true)
assert.equal(createHash('md5').update('hello').digest('hex'), '5d41402abc4b2a76b9719d911017c592')
assert.equal(createHash('sha256').update('hello').digest('hex').startsWith('2cf24dba5fb0a30e26e83b2ac5b9e29e'), true)

console.log('smoke tests passed')
