<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
</script>

<PageLayout width="reading" title="Create account">
	<h1>Create account</h1>
	<p>You can read every public article without an account.</p>
	<Notice title="Accounts are not available yet">
		Registration is still being developed and not possible yet.
	</Notice>
	<p class="links">
		Already have an account? <a href={resolve('/login')}>Sign in</a>
		<span aria-hidden="true">·</span>
		<a href={resolve('/')}>Back to the homepage</a>
	</p>
</PageLayout>

<style>
	h1 {
		margin-block-end: var(--space-3);
		font-size: var(--font-size-2xl);
	}

	p {
		margin-block-end: var(--space-4);
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}

	.links {
		margin-block: var(--space-4) 0;
	}
</style>
