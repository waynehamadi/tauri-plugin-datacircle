import { bestPlans, DatacircleError, listApis, searchPlans, type Plan } from '@datacircle/tauri-plugin'
import { openUrl } from '@tauri-apps/plugin-opener'

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T

function price(plan: Plan): string {
  return plan.perThousand === null ? 'contact' : `$${plan.perThousand.toFixed(2)} per 1,000`
}

function show(table: HTMLTableElement, plans: Plan[]) {
  table.replaceChildren(
    ...plans.map((plan) => {
      const row = table.insertRow()
      const link = Object.assign(document.createElement('a'), {
        href: plan.page,
        textContent: `${plan.provider} ${plan.plan}`
      })
      link.dataset.open = ''
      row.insertCell().textContent = plan.rank === null ? '' : `${plan.rank}.`
      row.insertCell().append(link)
      row.insertCell().textContent = `${plan.api}, ${plan.score ?? 'no'} score`
      row.insertCell().textContent = price(plan)
      return row
    })
  )
}

async function attempt(work: () => Promise<void>) {
  $('error').textContent = ''
  try {
    await work()
  } catch (error) {
    $('error').textContent = error instanceof DatacircleError ? `${error.status}: ${error.message}` : String(error)
  }
}

window.addEventListener('DOMContentLoaded', () => {
  const select = $<HTMLSelectElement>('api')
  const best = async () => show($('best'), (await bestPlans(select.value, 5)).plans)
  void attempt(async () => {
    for (const api of await listApis()) {
      select.add(new Option(`${api.api} (${api.plans} plans)`, api.slug))
    }
    await best()
  })
  select.addEventListener('change', () => attempt(best))
  $('search').addEventListener('submit', (event) => {
    event.preventDefault()
    const query = $<HTMLInputElement>('query').value
    void attempt(async () => show($('found'), (await searchPlans({ query, limit: 10 })).plans))
  })
  // Pages of datacircle.dev open in the browser, not in the app's window.
  document.addEventListener('click', (event) => {
    const link = (event.target as HTMLElement).closest<HTMLAnchorElement>('a[data-open]')
    if (link) {
      event.preventDefault()
      void openUrl(link.href)
    }
  })
})
