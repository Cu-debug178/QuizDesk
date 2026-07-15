export function createOptionPresentation(
  keys: string[],
  shuffle: boolean,
  random = Math.random,
) {
  const order = [...keys]
  if (!shuffle) return order

  for (let index = order.length - 1; index > 0; index -= 1) {
    const target = Math.floor(random() * (index + 1))
    ;[order[index], order[target]] = [order[target]!, order[index]!]
  }
  return order
}

export function validateOptionOrder(canonical: string[], order: string[]) {
  return canonical.length === order.length
    && [...canonical].sort().join('\0') === [...order].sort().join('\0')
}

export function resolveOptionOrder(canonical: string[], saved: string[]) {
  if (!validateOptionOrder(canonical, saved)) throw new Error('场次中的选项顺序无效')
  return [...saved]
}

export function canonicalKeyAt(order: string[], displayIndex: number) {
  const key = order[displayIndex]
  if (!key) throw new Error('选项位置不存在')
  return key
}

export function canonicalAnswer(order: string[], displayIndexes: number[]) {
  return displayIndexes.map((index) => canonicalKeyAt(order, index)).sort().join('')
}
