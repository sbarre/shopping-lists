import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins, loadEnv } from 'vite-plus';

// When APP_URL names another host (e.g. a Tailscale MagicDNS name), serve dev assets on that interface only...
const appHost = new URL(loadEnv('development', process.cwd(), 'APP_').APP_URL ?? 'http://localhost').hostname;
const remoteHost = ['localhost', '127.0.0.1', '[::1]'].includes(appHost) ? null : appHost;

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**', 'vendor/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'vendor/**'],
    },
    test: {
        include: ['resources/js/**/*.test.{ts,tsx}'],
        environment: 'happy-dom',
        // Testing Library unmounts between tests only when `afterEach` is a global...
        globals: true,
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
    ]),
    server: {
        host: remoteHost ?? 'localhost',
        ...(remoteHost && { hmr: { host: remoteHost }, allowedHosts: [remoteHost] }),
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
