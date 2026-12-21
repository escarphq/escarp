<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		countPendingRegisterEntries,
		hasWorkLeft,
		type RedactionCaseCheck
	} from './case-check.ts';

	interface Props {
		check: RedactionCaseCheck;
	}

	let { check }: Props = $props();

	const MAX_SHOWN = 25;

	const workLeft = $derived(hasWorkLeft(check));
	const pendingEntries = $derived(countPendingRegisterEntries(check));
</script>

{#snippet article(id: string)}
	<a href={resolveArticlePath({ slug: id })}><code>{id}</code></a>
{/snippet}

{#snippet more(total: number)}
	{#if total > MAX_SHOWN}
		<li class="more">{m.console_redaction_case_check_more({ count: total - MAX_SHOWN })}</li>
	{/if}
{/snippet}

<div class="result">
	{#if workLeft}
		<Notice tone="danger" title={m.console_redaction_case_check_open_title()}>
			{m.console_redaction_case_check_open_text()}
		</Notice>
	{:else if pendingEntries === 0}
		<Notice tone="success" title={m.console_redaction_case_check_clear_title()}>
			{m.console_redaction_case_check_clear_text()}
		</Notice>
	{/if}
	{#if check.articleHitsTruncated}
		<Notice tone="danger" title={m.console_redaction_case_check_truncated()} />
	{/if}
	{#if check.articleHits.length > 0}
		<section>
			<h4>{m.console_redaction_case_check_article_hits({ count: check.articleHits.length })}</h4>
			<ul>
				{#each check.articleHits.slice(0, MAX_SHOWN) as hit (hit.revisionId)}
					<li>
						{@render article(hit.articleId)}
						<span>
							{m.console_redaction_case_check_version()} <code>{hit.revisionId}</code>
							· {m.console_redaction_case_check_elements({ count: hit.elementIds.length })}
						</span>
					</li>
				{/each}
				{@render more(check.articleHits.length)}
			</ul>
		</section>
	{/if}
	{#if check.profileHits.length > 0}
		<section>
			<h4>{m.console_redaction_case_check_profile_hits({ count: check.profileHits.length })}</h4>
			<ul>
				{#each check.profileHits.slice(0, MAX_SHOWN) as hit (`${hit.profileId}-${hit.elementId}`)}
					<li><code>{hit.profileId}</code></li>
				{/each}
				{@render more(check.profileHits.length)}
			</ul>
		</section>
	{/if}
	{#if check.renamedHits.length > 0}
		<section>
			<h4>{m.console_redaction_case_check_renamed_hits({ count: check.renamedHits.length })}</h4>
			<p>{m.console_redaction_case_check_renamed_text()}</p>
			<ul>
				{#each check.renamedHits.slice(0, MAX_SHOWN) as hit (`${hit.revisionId}-${hit.elementId}`)}
					<li>
						{@render article(hit.articleId)}
						<span>{m.console_redaction_case_check_version()} <code>{hit.revisionId}</code></span>
					</li>
				{/each}
				{@render more(check.renamedHits.length)}
			</ul>
		</section>
	{/if}
	{#if check.translations.length > 0}
		<section>
			<h4>{m.console_redaction_case_check_translations({ count: check.translations.length })}</h4>
			<ul>
				{#each check.translations.slice(0, MAX_SHOWN) as translation (translation.articleId)}
					<li>{@render article(translation.articleId)}</li>
				{/each}
				{@render more(check.translations.length)}
			</ul>
		</section>
	{/if}
	{#if check.leftInPlace.length > 0}
		<section>
			<h4>{m.console_redaction_case_check_left({ count: check.leftInPlace.length })}</h4>
			<p>{m.console_redaction_case_check_left_text()}</p>
			<ul>
				{#each check.leftInPlace.slice(0, MAX_SHOWN) as kept (`${kept.redactionId}-${kept.revisionId}`)}
					<li>
						<span>{m.console_redaction_case_check_version()} <code>{kept.revisionId}</code></span>
						<span>
							{kept.treatment === 'unchanged'
								? m.console_redaction_case_check_kept_unchanged()
								: m.console_redaction_case_check_kept_remapped()}
						</span>
					</li>
				{/each}
				{@render more(check.leftInPlace.length)}
			</ul>
		</section>
	{/if}
	<section>
		<h4>{m.console_redaction_case_check_register()}</h4>
		<p>
			{pendingEntries === 0
				? m.console_redaction_case_check_register_complete({ count: check.registerEntries.length })
				: m.console_redaction_case_check_register_pending({
						pending: pendingEntries,
						total: check.registerEntries.length
					})}
		</p>
	</section>
</div>

<style>
	.result,
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	h4 {
		font-size: var(--font-size-md);
	}

	p {
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.more {
		color: var(--color-text-muted);
	}
</style>
