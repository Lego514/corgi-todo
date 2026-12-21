import { join } from 'node:path'
import { openCache } from './coach-cache.ts'

const production = 'https://coach.legoli.dev/api/v1'
const web = 'https://coach.legoli.dev/#/'
type Dict = Record<string,unknown>
function requireValue(ok: unknown): asserts ok {
  if (!ok) throw new Error('format')
}
function obj(v: unknown): Dict {
  requireValue(v && typeof v === 'object' && !Array.isArray(v))
  return v as Dict
}
function list(v: unknown): unknown[] {
  requireValue(Array.isArray(v))
  return v
}
function num(v: unknown) {
  requireValue(typeof v === 'number' && Number.isSafeInteger(v) && v >= 0 && v <= 0xffffffff)
  return v
}
function text(v: unknown, n = 180) {
  requireValue(typeof v === 'string' && v.length <= n && !/[\x00-\x1f]/.test(v))
  return v
}
function flag(v: unknown) {
  requireValue(typeof v === 'boolean')
  return v
}
function day(v: unknown) {
  const d = text(v,10)
  requireValue(/^\d{4}-\d\d-\d\d$/.test(d) && Number.isFinite(Date.parse(d)) && new Date(d).toISOString().startsWith(d))
  return d
}
function instant(v: unknown) {
  const s = text(v,40)
  requireValue(/T.*(Z|[+-]\d\d:\d\d)$/.test(s) && Number.isFinite(Date.parse(s)))
  return s
}
function version(v: unknown) {
  const s = text(v,256)
  requireValue(/^\d+$/.test(s))
  return s
}
function one(v: unknown, choices: string[]) {
  const s = text(v)
  requireValue(choices.includes(s))
  return s
}

function problems(v: unknown, review: boolean) {
  return list(v).map(value => {
    const p = obj(value)
    const id = num(p.id)
    return {
      id, title: text(p.title,4096), difficulty: one(p.difficulty,['Easy','Medium','Hard']),
      url: web + (review ? 'review?problem=' : 'practice/') + id,
      premium: flag(p.premium), rewrite: review && flag(p.rewrite),
      overdue: review ? num(p.overdueDays) : 0,
      tag: review ? one(p.status,['overdue','due','confirm','sprintEarly']) : one(p.reason,['next','mix','reinforce','focus','topUp'])
    }
  })
}

export function normalizeToday(raw: unknown, zone = Intl.DateTimeFormat().resolvedOptions().timeZone) {
  const r = obj(raw)
  requireValue(r.apiVersion === 1 && r.timezone === zone)
  const date = day(r.date), end = Date.parse(instant(r.dayEndsAt)), generated = Date.parse(instant(r.generatedAt))
  // 即使第一次取到的是過期範例，也讓桌面明確顯示資料日期並限制重試。
  const sprint = r.sprint == null ? null : obj(r.sprint)
  const a = obj(r.activity), c = obj(a.coding), speak = obj(a.speaking)
  const s = obj(r.streak), rev = obj(r.reviews), fresh = obj(r.newProblems)
  const pending = list(s.pendingMakeUps).map(x => day(obj(x).deadline)).sort()
  return {
    date, end, generated, zone, interview: sprint ? day(sprint.interviewDate) : null, version: version(r.dataVersion), streak: num(s.days), freezes: num(s.freezes),
    makeup: pending[0] ?? '', practiced: flag(a.practiced), coding: flag(a.codingPracticed),
    problems: num(c.problems), solo: num(c.solo), hint: num(c.hint), solution: num(c.solution), fail: num(c.notYet),
    recalled: num(a.recalled), cards: num(obj(a.cards).reviews), explanations: num(speak.explanations),
    behavioral: num(speak.behavioral), mocks: num(speak.mockInterviews),
    reviews: problems(rev.items,true), due: num(rev.dueTotal), later: num(rev.later), done: num(rev.doneToday),
    fresh: problems(fresh.items,false), started: num(fresh.startedToday), goal: num(fresh.dailyGoal),
    easier: flag(fresh.easierToday)
  }
}

function attempt(v: unknown) {
  const row = obj(v)
  return {
    uid: text(row.uid,64), day: day(row.day), at: instant(row.at), id: num(row.problemId),
    counts: flag(row.countsAsPractice), title: row.title == null ? '' : text(row.title,4096), mode: one(row.mode,['practice','review','mock','explain','import']),
    coding: flag(row.coding), recalled: flag(row.recalled), minutes: row.minutes == null ? null : num(row.minutes),
    rating: one(row.rating,['solo','hint','solution','fail']), hints: num(row.hints), saw: flag(row.sawSolution),
    stuck: list(row.stuck).map(x=>text(x,60))
  }
}
type Daily = ReturnType<typeof normalizeToday>
type History = { cursor: string, rows: ReturnType<typeof attempt>[], complete: boolean }
type State = { today: Daily, checked: number, history?: History, etag?: string }
type Message = { session?: Omit<State,'etag'>, error?: string, retry?: number, partial?: boolean, verified?: boolean }
type Options = { request?: typeof fetch, now?: () => number, zone?: string, limit?: number, community?: boolean,
  preview?: (msg: Message) => void, timeoutMs?: number, verifyOnly?: boolean }

class Failure extends Error {
  retry: number
  constructor(code: string, retry = 0) { super(code); this.retry = retry }
}
const codes: Record<number, string[]> = {
  400:['invalid_request'], 401:['unauthorized','invalid_token','token_expired'],
  403:['insufficient_scope'], 404:['not_found'], 429:['rate_limited'],
  500:['server_error'], 501:['not_implemented'], 503:['unavailable']
}
async function rejectResponse(res: Response): Promise<never> {
  const allowed = codes[res.status] ?? ['server_error']
  const code = (await res.json().catch(()=>null))?.error?.code
  const seconds = Number(res.headers.get('retry-after'))
  const retry = [429,503].includes(res.status) ?
    (Number.isSafeInteger(seconds) && seconds > 0 ? seconds : 30) : 0
  throw new Failure(allowed.includes(code) ? code : allowed[0],retry)
}

function endpoint(raw: string, key: string) {
  let url: URL
  try { url = new URL(raw) } catch { throw new Failure('config') }
  const local = ['localhost','127.0.0.1','[::1]'].includes(url.hostname)
  if (url.username || url.password || url.hash || url.search ||
      (url.protocol !== 'https:' && !(local && url.protocol === 'http:' && key.startsWith('lcc_fake_') && key.length !== 47))) {
    throw new Failure('config')
  }
  return url.href.replace(/\/+$/,'')
}

export async function synchronize(env: NodeJS.ProcessEnv, opts: Options = {}): Promise<Message> {
  const key = env.LEETCODE_COACH_KEY?.trim()
  if (!key) return {error:'missing'}
  if (!/^lcc_[A-Za-z0-9_-]{20,160}$/.test(key)) return {error:'invalid_token'}
  if (!env.LOCALAPPDATA) return {error:'cache'}
  const zone = opts.zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone
  const now = opts.now ?? Date.now
  let state: State | undefined
  let attempts = false
  let cache: ReturnType<typeof openCache> | undefined
  function message(error?: string, retry?: number): Message {
    const session = state && {today:state.today,checked:state.checked,history:state.history}
    return {session,error,retry,partial: attempts && !!error}
  }
  function save(next: State) {
    try { cache!.write(next) } catch { throw new Failure('cache') }
    state = next
  }
  try {
    const base = endpoint(env.LEETCODE_COACH_BASE_URL || production,key)
    cache = openCache(join(env.LOCALAPPDATA,'CorgiTodo'),base,key)
    if (!opts.verifyOnly) {
      try { state = cache.read() } catch { throw new Failure('cache') }
    }
    if (state && state.today.zone === zone) opts.preview?.(message())
    else state = undefined
    async function get(route: string, etag?: string) {
      const headers = new Headers({Authorization:'Bearer '+key, Accept:'application/json'})
      if (etag) headers.set('If-None-Match',etag)
      const signal = AbortSignal.timeout(opts.timeoutMs ?? 90_000)
      const res = await (opts.request ?? fetch)(base+route, {
        method:'GET', headers,redirect:'error',credentials:'omit',cache:'no-store',signal
      })
      if (res.status === 304 && etag) return {unchanged:true as const}
      if (!res.ok) return rejectResponse(res)
      requireValue(res.headers.get('content-type')?.includes('application/json'))
      const data = obj(await res.json())
      requireValue(data.apiVersion === 1)
      return {unchanged:false as const,data,etag:res.headers.get('etag') ?? undefined}
    }
    const daily = await get('/today?tz='+encodeURIComponent(zone),state?.etag)
    const today = daily.unchanged ? state!.today : normalizeToday(daily.data,zone)
    // Test a replacement key without reading, replacing or clearing the current account cache.
    if (opts.verifyOnly) return {verified:true}
    const etag = daily.unchanged ? state?.etag : daily.etag
    const previous = state?.history
    save({today,checked:now(),etag,history:previous && {...previous,complete:false}})
    attempts = true
    let cursor = previous?.cursor ?? ''
    const rows = new Map((previous?.rows ?? []).map(r=>[r.uid,r]))
    const seen = new Set([cursor])
    for (;;) {
      const page = await get('/attempts?limit='+(opts.limit ?? 500)+(cursor ? '&cursor='+cursor : ''))
      requireValue(!page.unchanged)
      const next = version(page.data.nextCursor), more = flag(page.data.hasMore)
      const items = list(page.data.items)
      requireValue(!(more || items.length) || !seen.has(next))
      for (const item of items) {
        const row = obj(item), uid = text(row.uid,64)
        requireValue(/^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i.test(uid))
        if (flag(row.deleted)) rows.delete(uid)
        else rows.set(uid,attempt(row))
      }
      const ordered = [...rows.values()].sort((a,b)=>Date.parse(b.at)-Date.parse(a.at)||a.uid.localeCompare(b.uid))
      save({...state!, history:{rows:ordered,complete:!more,cursor:next}})
      if (!more) return message()
      seen.add(next)
      cursor = next
    }
  } catch (err) {
    const failure = err instanceof Failure ? err : new Failure(
      err instanceof Error && err.message === 'format' ? 'format' :
      err instanceof Error && err.name === 'TimeoutError' ? 'timeout' : 'offline')
    const code = failure.message
    if (['unauthorized','invalid_token','token_expired'].includes(code) ||
        (!attempts && code === 'insufficient_scope')) {
      state = undefined
      try { if (!opts.verifyOnly) cache?.clear() } catch { /* 授權錯誤仍須停止更新 */ }
    } else if (attempts && state && code === 'insufficient_scope') {
      state = {...state,history:undefined}
      try { cache?.write(state) } catch { return message('cache') }
    }
    return message(code,failure.retry)
  }
}
