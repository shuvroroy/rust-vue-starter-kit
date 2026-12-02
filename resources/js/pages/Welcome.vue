<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';
import { ArrowUpRight, Terminal } from '@lucide/vue';
import { dashboardUrl } from '@/lib/teamUrls';
import '../../css/welcome.css';
import crateArtwork from '../../images/cargo-crate.svg';

defineProps<{ frameworkVersion: string }>();
const page = usePage();
</script>

<template>
    <Head title="Welcome" />
    <div class="kit-welcome flex min-h-screen flex-col items-center p-6 lg:justify-center lg:p-8">
        <header class="mb-6 w-full max-w-[335px] text-sm not-has-[nav]:hidden lg:max-w-4xl">
            <nav aria-label="Account" class="flex items-center justify-end gap-4">
                <Link
                    v-if="page.props.auth.user"
                    :href="dashboardUrl(page.props.currentTeam)"
                    class="inline-block rounded-sm border border-(--nav-border) px-5 py-1.5 text-sm leading-normal hover:border-(--nav-border-hover)"
                >
                    Dashboard
                </Link>
                <template v-else>
                    <Link
                        href="/login"
                        class="inline-block rounded-sm border border-transparent px-5 py-1.5 text-sm leading-normal hover:border-(--nav-border)"
                    >
                        Log in
                    </Link>
                    <Link
                        v-if="page.props.canRegister"
                        href="/register"
                        class="inline-block rounded-sm border border-(--nav-border) px-5 py-1.5 text-sm leading-normal hover:border-(--nav-border-hover)"
                    >
                        Register
                    </Link>
                </template>
            </nav>
        </header>
        <div
            class="flex w-full items-center justify-center lg:grow motion-safe:transition-opacity motion-safe:duration-750 motion-safe:starting:opacity-0"
        >
            <main class="w-full max-w-[335px] lg:max-w-4xl">
                <div class="kit-cover">
                    <section class="kit-intro" aria-labelledby="welcome-heading">
                        <h1 id="welcome-heading">Rust&nbsp;<span>+</span>&nbsp;Vue starter&nbsp;kit</h1>
                        <p>
                            Inertia connects the Rust backend to Vue, with authentication and account settings built in.
                        </p>
                        <div class="kit-actions">
                            <a class="kit-primary" href="https://laravel.com/rust/docs/installation">
                                <svg
                                    aria-hidden="true"
                                    width="16"
                                    height="16"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                >
                                    <path d="M12 7v14" />
                                    <path
                                        d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"
                                    />
                                </svg>
                                Read the docs
                            </a>
                            <a class="kit-text-link" href="https://cloud.laravel.com">
                                Deploy <ArrowUpRight :size="15" aria-hidden="true" />
                            </a>
                        </div>
                    </section>
                    <figure class="kit-art">
                        <div class="kit-drawing">
                            <img :src="crateArtwork" width="440" height="370" alt="" />
                        </div>
                        <figcaption>
                            <span><Terminal :size="15" aria-hidden="true" /> Laravel for Rust</span>
                            <span>v{{ frameworkVersion }}</span>
                        </figcaption>
                    </figure>
                </div>
                <a class="kit-book" href="https://doc.rust-lang.org/book/">
                    The Rust Programming Language <ArrowUpRight :size="13" aria-hidden="true" />
                </a>
            </main>
        </div>
        <div aria-hidden="true" class="hidden h-14.5 lg:block" />
    </div>
</template>
