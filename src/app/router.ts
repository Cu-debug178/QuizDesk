import { createRouter, createWebHashHistory } from 'vue-router'

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/subjects' },
    { path: '/subjects', component: () => import('../views/SubjectsView.vue') },
    { path: '/subjects/:subjectId', component: () => import('../views/SubjectDetailView.vue') },
    { path: '/quiz/:sessionId', component: () => import('../views/QuizView.vue') },
    { path: '/settings/shortcuts', component: () => import('../views/ShortcutSettingsView.vue') },
    { path: '/import', component: () => import('../views/ImportView.vue') },
    { path: '/:pathMatch(.*)*', redirect: '/subjects' },
  ],
  scrollBehavior: () => ({ top: 0 }),
})
