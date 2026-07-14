import { createHash } from 'node:crypto'
import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises'
import { basename, dirname, extname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const legacyRoot = resolve(projectRoot, '..', 'javaWeb')
const resourceRoot = join(projectRoot, 'src-tauri', 'resources')
const sourceOutput = join(resourceRoot, 'legacy-sources')

const bankSource = await readFile(join(legacyRoot, 'question-bank.js'), 'utf8')
const jsonStart = bankSource.indexOf('{')
const jsonEnd = bankSource.lastIndexOf('}')
if (jsonStart < 0 || jsonEnd < jsonStart) throw new Error('Legacy question bank wrapper is invalid')

const legacyBank = JSON.parse(bankSource.slice(jsonStart, jsonEnd + 1))
const selectedFiles = new Set([
  '期中测试.mhtml',
  '线上测试1.pdf',
  '线上测试2.pdf',
  '线上测试3.mhtml',
  '线上测试4.mhtml',
  '线上测试5.mhtml',
  '线上测试6.mhtml',
  '线上测试7.mhtml',
  '线上测试8mhtml.mhtml',
])

const sourceForQuestion = {
  期中测试: '期中测试.mhtml',
  '线上测试1 PDF': '线上测试1.pdf',
  '线上测试2 PDF': '线上测试2.pdf',
  线上测试3: '线上测试3.mhtml',
  线上测试4: '线上测试4.mhtml',
  线上测试5: '线上测试5.mhtml',
  线上测试6: '线上测试6.mhtml',
  线上测试7: '线上测试7.mhtml',
  线上测试8: '线上测试8mhtml.mhtml',
}

const typeMap = {
  单选题: 'single_choice',
  多选题: 'multiple_choice',
  判断题: 'true_false',
  填空题: 'fill_blank',
}

const normalizeStem = (value) => value.toLowerCase().replace(/\s+/g, ' ').trim()
const fingerprint = (value) => createHash('sha256').update(normalizeStem(value)).digest('hex')
const sha256 = (content) => createHash('sha256').update(content).digest('hex')

await mkdir(sourceOutput, { recursive: true })
const sourceNames = (await readdir(legacyRoot))
  .filter((name) => ['.mhtml', '.pdf'].includes(extname(name).toLowerCase()))
  .sort((a, b) => a.localeCompare(b, 'zh-CN'))

const sources = []
for (const name of sourceNames) {
  const sourcePath = join(legacyRoot, name)
  const bytes = await readFile(sourcePath)
  const hash = sha256(bytes)
  await copyFile(sourcePath, join(sourceOutput, name))
  sources.push({
    id: `source-${hash.slice(0, 24)}`,
    originalName: name,
    sourceType: extname(name).slice(1).toLowerCase(),
    sha256: hash,
    sizeBytes: bytes.byteLength,
    selectedForSeed: selectedFiles.has(name),
    parseStatus: name === '模拟考试.pdf' ? 'unsupported' : name === '线上测试3.pdf' ? 'duplicate' : 'parsed',
  })
}

const sourceByName = new Map(sources.map((source) => [source.originalName, source]))
const questions = legacyBank.questions.map((question) => {
  const sourceFileName = sourceForQuestion[question.source]
  if (!sourceFileName || !sourceByName.has(sourceFileName)) {
    throw new Error(`No source file mapping for ${question.source}`)
  }
  const answerStatus = question.answerSource === 'official'
    ? String(question.answer ?? '').trim() ? 'official' : 'missing'
    : 'student_marked_unverified'
  return {
    ...question,
    questionType: typeMap[question.type] ?? 'unknown',
    answerStatus,
    sourceFileName,
    sourceFileId: sourceByName.get(sourceFileName).id,
    duplicateFingerprint: fingerprint(question.stem),
  }
})

const duplicateGroups = [...Map.groupBy(questions, (question) => question.duplicateFingerprint).values()]
  .filter((group) => group.length > 1).length

const audit = {
  total: questions.length,
  uniqueIds: new Set(questions.map((question) => question.id)).size,
  byType: Object.fromEntries([...Map.groupBy(questions, (question) => question.type).entries()].map(([key, value]) => [key, value.length])),
  answerStatus: Object.fromEntries([...Map.groupBy(questions, (question) => question.answerStatus).entries()].map(([key, value]) => [key, value.length])),
  sourceFiles: sources.length,
  duplicateGroups,
}

const expected = {
  total: 374,
  uniqueIds: 374,
  byType: { 单选题: 169, 判断题: 120, 填空题: 85 },
  answerStatus: { student_marked_unverified: 50, official: 323, missing: 1 },
  sourceFiles: 11,
  duplicateGroups: 24,
}
const auditMatches = audit.total === expected.total
  && audit.uniqueIds === expected.uniqueIds
  && audit.sourceFiles === expected.sourceFiles
  && audit.duplicateGroups === expected.duplicateGroups
  && Object.entries(expected.byType).every(([key, count]) => audit.byType[key] === count)
  && Object.entries(expected.answerStatus).every(([key, count]) => audit.answerStatus[key] === count)
if (!auditMatches) {
  throw new Error(`Legacy audit mismatch:\n${JSON.stringify({ expected, actual: audit }, null, 2)}`)
}

const seed = {
  schemaVersion: 1,
  generatedAt: legacyBank.generatedAt,
  bank: { id: 'bank-java-web', name: 'Java Web 原始题库', description: '由原离线刷题原型迁移的题库' },
  defaultProfile: { id: 'profile-default', name: '默认档案' },
  sources,
  questions,
  audit,
}

await writeFile(join(resourceRoot, 'legacy-question-bank.json'), `${JSON.stringify(seed, null, 2)}\n`, 'utf8')
console.log(`Prepared ${audit.total} questions from ${audit.sourceFiles} source files; ${audit.duplicateGroups} duplicate groups flagged.`)
