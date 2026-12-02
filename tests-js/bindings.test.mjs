// The bindings' commands, arguments and errors, on Tauri's own IPC mock. The commands themselves, through a real
// webview's IPC and the app's capabilities, are tested by examples/tauri-app/src-tauri/tests/ipc.rs.

import assert from 'node:assert/strict'
import { afterEach, test } from 'node:test'

globalThis.window = globalThis
const { mockIPC, clearMocks } = await import('@tauri-apps/api/mocks')
const datacircle = await import('../dist-js/index.js')
const required = (await import('node:module')).createRequire(import.meta.url)
const common = required('../dist-js/index.cjs')

afterEach(() => clearMocks())

function record(answer) {
  const seen = []
  mockIPC((cmd, args) => {
    seen.push([cmd, JSON.parse(JSON.stringify(args ?? {}))])
    return answer(cmd, args)
  })
  return seen
}

test('each function invokes its command with its arguments', async () => {
  const seen = record((cmd) => ({ cmd }))
  assert.deepEqual(await datacircle.listApis(), { cmd: 'plugin:datacircle|list_apis' })
  await datacircle.bestPlans('email-finder')
  await datacircle.bestPlans('email-finder', 3)
  await datacircle.searchPlans()
  await datacircle.searchPlans({ api: 'email-finder', query: 'bright data', sort: 'price', limit: 5, offset: 2 })
  await datacircle.provider('bright-data')
  await datacircle.provider('bright-data', 'best')
  assert.deepEqual(seen, [
    ['plugin:datacircle|list_apis', {}],
    ['plugin:datacircle|best_plans', { slug: 'email-finder' }],
    ['plugin:datacircle|best_plans', { slug: 'email-finder', limit: 3 }],
    ['plugin:datacircle|search_plans', { search: {} }],
    [
      'plugin:datacircle|search_plans',
      { search: { api: 'email-finder', query: 'bright data', sort: 'price', limit: 5, offset: 2 } }
    ],
    ['plugin:datacircle|provider', { slug: 'bright-data' }],
    ['plugin:datacircle|provider', { slug: 'bright-data', plans: 'best' }]
  ])
})

test("the plugin's errors are thrown as DatacircleError", async () => {
  const fault = {
    status: 404,
    apiStatus: 404,
    message: 'no API has the slug nope',
    answer: { error: 'no API has the slug nope', slugs: ['email-finder'] },
    retryAfter: null
  }
  record(() => {
    throw fault
  })
  const error = await datacircle.bestPlans('nope').catch((error) => error)
  assert.ok(error instanceof datacircle.DatacircleError)
  assert.ok(error instanceof Error)
  assert.deepEqual(
    [error.name, error.status, error.apiStatus, error.message, error.answer.slugs, error.retryAfter],
    ['DatacircleError', 404, 404, 'no API has the slug nope', ['email-finder'], null]
  )
})

test("Tauri's own refusals are thrown as they came", async () => {
  const refusal = 'datacircle.list_apis not allowed. Permissions associated with this command: datacircle:allow-list-apis'
  record(() => {
    throw refusal
  })
  assert.equal(await datacircle.listApis().catch((error) => error), refusal)
})

test('the CommonJS build exports the same', () => {
  assert.deepEqual(Object.keys(common).sort(), Object.keys(datacircle).sort())
  assert.deepEqual(Object.keys(datacircle).sort(), [
    'DatacircleError',
    'bestPlans',
    'listApis',
    'provider',
    'searchPlans'
  ])
})
