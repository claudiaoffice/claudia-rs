// A single-page app: it only talks to a claudia server over a WebSocket, so there is nothing to render on a server.
// Fonts come from npm packages and are bundled into the build: the page makes no request to any other site.
export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  ssr: false,
  devtools: { enabled: false },
  telemetry: false,
  css: [
    '@fontsource/inter/latin-400.css',
    '@fontsource/inter/latin-500.css',
    '@fontsource/fraunces/latin-400.css',
    '@fontsource/fraunces/latin-500.css',
    '@fontsource/jetbrains-mono/latin-400.css',
    '@fontsource/sacramento/latin-400.css',
    '~/assets/tokens.css',
    '~/assets/app.css',
  ],
  app: {
    // The one-size-fits-all build-time default, before a document is open and app.vue's own watchEffect takes
    // over to say which app (composes, computes, creates) actually opened in this tab.
    head: {
      // English until a workspace has loaded another language's catalog and says so (lib/i18n.ts, `setPageLanguage`).
      htmlAttrs: { lang: 'en' },
      title: 'Claudia',
      meta: [{ name: 'viewport', content: 'width=device-width, initial-scale=1' }],
      link: [{ rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
    },
  },
  // CODE-39: the components are grouped in folders by app and purpose (`sheet/`, `text/`, `slide/`, `start/`,
  // `admin/`, `dialogs/`, `document/`, `styles/`, `ui/`). A component keeps its own name wherever it sits: a folder
  // says where it belongs, and moving it to another must not rename it in every template that uses it.
  components: [{ path: '~/components', pathPrefix: false }],
  typescript: { strict: true },
})
