/**
 * 导入流程的展示层映射，任务列表与任务详情共用。
 * 之前 stage 中文名只在列表里有、详情页直接渲染英文枚举值，
 * provider 的兜底文案也各写各的（'chaoxing' vs '学习通'）。
 */

export function stageLabel(stage: string): string {
  const map: Record<string, string> = {
    queued: '排队中',
    authenticating: '登录中',
    discovering: '发现来源',
    fetching: '获取数据',
    parsing: '解析题目',
    review: '等待审核',
    importing: '导入中',
    completed: '已完成',
    failed: '失败',
    cancelling: '取消中',
    cancelled: '已取消',
  }
  return map[stage] ?? stage
}

export function providerLabel(provider: string | null | undefined): string {
  const map: Record<string, string> = {
    chaoxing: '学习通',
  }
  if (!provider) return '学习通'
  return map[provider] ?? provider
}

export function sourceKindLabel(kind: string): string {
  const map: Record<string, string> = {
    self_test: '自测',
    completed_assignment: '作业',
    published_exam: '考试',
  }
  return map[kind] ?? kind
}
