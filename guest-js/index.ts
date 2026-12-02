// Datacircle's open API from a Tauri app's webview: find the best GTM APIs. Each function invokes a command of the
// plugin, tauri-plugin-datacircle, which makes the call from the app's Rust side. No key. https://datacircle.dev

import { invoke, type InvokeArgs } from '@tauri-apps/api/core'

/** The plan an API's sheet ranks first. */
export interface TopPlan {
  provider: string
  plan: string
  /** Its score out of 100, null until its call is benchmarked. */
  score: number | null
  /** What 1,000 items cost on it, in dollars, null with no public price. */
  perThousand: number | null
  [key: string]: unknown
}

/** One API on the sheet, as `GET /apis` gives it. */
export interface Api {
  /** Its name, as "Employee email". */
  api: string
  /** Its slug, as "email-finder". */
  slug: string
  /** How many plans it has. */
  plans: number
  /** How many providers it has. */
  providers: number
  /** Its sheet on datacircle.dev, its plans and their prices. */
  sheetPage: string | null
  /** Its best page on datacircle.dev, which ranks its providers. Null where it has none. */
  bestPage: string | null
  best: TopPlan | null
  [key: string]: unknown
}

/**
 * One plan of one API, every key as the API gave it: about 90, its terms, its limits, its fields...
 * What each means: https://datacircle.dev/fields
 */
export interface Plan {
  provider: string
  api: string
  /** Its name on the provider's pricing page. */
  plan: string
  /** Its place among its API's scored plans, 1 the best. Null on a plan with no score. */
  rank: number | null
  /** Its score out of 100 on Datacircle's benchmark, null until its call is benchmarked. */
  score: number | null
  /** What 1,000 items cost on it, in dollars, null with no public price. */
  perThousand: number | null
  /** What 1,000 items it has no answer for cost, in dollars. */
  notFoundPerThousand: number | null
  /** How you pay: "free", "monthly", "one-time", "contact"... */
  billing: string
  /** The plan's price, in its currency. */
  pay: number | null
  currency: string
  website: string
  pricingPage: string
  /** The plan's own page on datacircle.dev. */
  page: string
  [key: string]: unknown
}

/** An API's plans, best first, as `GET /apis/{slug}/best` gives them. */
export interface BestPlans {
  api: string
  slug: string
  sheetPage: string | null
  bestPage: string | null
  /** How many plans the API has. */
  total: number
  plans: Plan[]
  [key: string]: unknown
}

/** The plans a search found, as `GET /plans` gives them. */
export interface PlanSearch {
  /** How many plans were found. */
  total: number
  /** How many found plans were skipped first. */
  offset: number
  /** The API's sheet, when the search is one API's. */
  sheetPage?: string | null
  /** The API's best page, when the search is one API's. */
  bestPage?: string | null
  plans: Plan[]
  [key: string]: unknown
}

/** One API a provider sells, and its rank there. */
export interface ProviderApi {
  api: string
  slug: string
  /** The provider's place among the API's providers, 1 the best. Null where none of its plans has a rank. */
  rank: number | null
  sheetPage: string | null
  bestPage: string | null
  /** How many plans the provider has on the API. */
  planCount: number
  /** Its plans there, best first: none with `plans: 'none'`. */
  plans?: Plan[]
  [key: string]: unknown
}

/** One provider on each API it sells, as `GET /providers/{slug}` gives it. */
export interface Provider {
  provider: string
  /** Its slug, as "bright-data". */
  slug: string
  website: string
  apis: ProviderApi[]
  [key: string]: unknown
}

/** The order of a search's plans: best first, the provider's name A to Z, or $ per 1,000 lowest first. */
export type Sort = 'score' | 'provider' | 'price'

/** `GET /plans`' parameters, each optional. */
export interface Search {
  /** Only this API's plans: its name or slug, as "email-finder", in any case. */
  api?: string
  /** Words that must all appear in the provider's or plan's name, as "bright data". */
  query?: string
  /** "score" when left out. */
  sort?: Sort
  /** How many plans to give, 1 to 50. 10 when left out. */
  limit?: number
  /** How many found plans to skip first. 0 when left out. */
  offset?: number
}

/** Which of a provider's plans each of its APIs gives: every one, its best there alone, or none. */
export type ProviderPlans = 'all' | 'best' | 'none'

/**
 * A call that failed. `status` is the API's own for its refusals (404 for an unknown slug, 400, 429), with its
 * words in `message` and its JSON in `answer` (`slugs` lists every API's on a 404). An API that fails or can't be
 * reached is a 502, one past the plugin's timeout a 504.
 */
export class DatacircleError extends Error {
  status: number
  apiStatus: number | null
  answer: Record<string, unknown> | null
  retryAfter: string | null

  constructor(fault: {
    status: number
    apiStatus?: number | null
    message: string
    answer?: Record<string, unknown> | null
    retryAfter?: string | null
  }) {
    super(fault.message)
    this.name = 'DatacircleError'
    this.status = fault.status
    this.apiStatus = fault.apiStatus ?? null
    this.answer = fault.answer ?? null
    this.retryAfter = fault.retryAfter ?? null
  }
}

async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(`plugin:datacircle|${command}`, args)
  } catch (fault) {
    if (
      typeof fault === 'object' &&
      fault !== null &&
      typeof (fault as { status?: unknown }).status === 'number' &&
      typeof (fault as { message?: unknown }).message === 'string'
    ) {
      throw new DatacircleError(fault as ConstructorParameters<typeof DatacircleError>[0])
    }
    // A refusal of Tauri's own, as a command the app's capabilities don't allow, as Tauri gave it.
    throw fault
  }
}

/** `GET /apis`: every API on the sheet, in its order, with its slug, its counts and its best plan. */
export async function listApis(): Promise<Api[]> {
  return await call<Api[]>('list_apis')
}

/** `GET /apis/{slug}/best`: an API's plans, best first by score, each with its rank. `limit`: 1 to 50, 10 when left out. */
export async function bestPlans(slug: string, limit?: number): Promise<BestPlans> {
  return await call<BestPlans>('best_plans', { slug, limit })
}

/** `GET /plans`: every plan, or an API's, or those whose provider or plan name holds every word of `query`. */
export async function searchPlans(search: Search = {}): Promise<PlanSearch> {
  return await call<PlanSearch>('search_plans', { search })
}

/** `GET /providers/{slug}`: one provider on each API it sells, with its rank there. `plans`: "all" when left out. */
export async function provider(slug: string, plans?: ProviderPlans): Promise<Provider> {
  return await call<Provider>('provider', { slug, plans })
}
