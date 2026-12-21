<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { OpenCopies } from './api.ts';

	interface Props {
		copies: OpenCopies;
	}

	let { copies }: Props = $props();

	const count = $derived(copies.articles.length + copies.profiles.length);
</script>

{#if count > 0}
	<Notice tone="danger" title={m.console_redaction_copies_title({ count })}>
		<p>{m.console_redaction_copies_text()}</p>
		<ul>
			{#each copies.articles as articleId (articleId)}
				<li>
					<a href={resolveArticlePath({ slug: articleId })} target="_blank" rel="noopener">
						{m.console_redaction_copy_article({ id: articleId })}
					</a>
					·
					<a
						href={resolve(`/console/redactions/new?article=${encodeURIComponent(articleId)}`)}
						target="_blank"
						rel="noopener"
					>
						{m.console_redaction_copy_remove()}
						<span class="visually-hidden">{articleId}</span>
					</a>
				</li>
			{/each}
			{#each copies.profiles as identityId (identityId)}
				<li>{m.console_redaction_copy_profile({ id: identityId })}</li>
			{/each}
		</ul>
	</Notice>
{/if}

<style>
	ul {
		display: grid;
		gap: var(--space-1);
		margin: var(--space-2) 0 0;
		padding-inline-start: var(--space-4);
	}

	li {
		overflow-wrap: anywhere;
	}
</style>
