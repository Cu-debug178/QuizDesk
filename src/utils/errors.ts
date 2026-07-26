/** 把任意抛出的值安全地转成用户可读的消息。各 store 统一使用，不再各写一遍。 */
export function toErrorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause)
}
