<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import type { StoredRedaction } from './api.ts';
	import { describeRedactionCategory } from './categories.ts';
	import RegisterStatus from './RegisterStatus.svelte';
	import { listCountEffects } from './result-effects.ts';
	import { listStoredTargets } from './stored-targets.ts';

	interface Props {
		redaction: StoredRedaction;
	}

	let { redaction }: Props = $props();

	const session = getAccountSession();

	const effects = $derived(listCountEffects(redaction.affected));
	const targets = $derived(listStoredTargets(redaction));
</script>

{#snippet detail(label: string, value: string)}
	<div class="detail">
		<dt>{label}</dt>
		<dd>{value}</dd>
	</div>
{/snippet}

<article>
	<header>
		<h3>{redaction.caseReference}</h3>
		<RegisterStatus status={redaction.register} explained={false} />
	</header>
	<p class="meta">
		<time datetime={redaction.createdAt}>{formatRecordTime(redaction.createdAt)}</time>
		· {describeRedactionCategory(redaction.category)}
		·
		{#if redaction.subject.type === 'article'}
			<a href={resolveArticlePath({ slug: redaction.subject.id })}>
				{m.console_redaction_subject_article()}
			</a>
		{:else}
			{m.console_redaction_subject_profile()}
		{/if}
	</p>
	<p>{effects.length > 0 ? effects.join(' · ') : targets.join(' · ')}</p>
	<details>
		<summary>
			{m.console_redaction_details()}
			<span class="visually-hidden">{redaction.caseReference}</span>
		</summary>
		<div class="details">
			<RegisterStatus status={redaction.register} />
			<dl>
				{@render detail(m.console_redaction_detail_targets(), targets.join(' · '))}
				<div class="detail">
					<dt>{m.console_redaction_detail_actor()}</dt>
					<dd>
						{#if redaction.actorId === null}
							{m.console_audit_actor_server()}
						{:else if redaction.actorId === session.account?.id}
							{m.console_redaction_actor_you()}
						{:else}
							<code>{redaction.actorId}</code>
						{/if}
					</dd>
				</div>
				<div class="detail">
					<dt>
						{redaction.subject.type === 'article'
							? m.console_redaction_detail_article()
							: m.console_redaction_detail_profile()}
					</dt>
					<dd><code>{redaction.subject.id}</code></dd>
				</div>
				<div class="detail">
					<dt>{m.console_redaction_detail_id()}</dt>
					<dd><code>{redaction.id}</code></dd>
				</div>
				{#if redaction.replayOf !== null}
					<div class="detail">
						<dt>{m.console_redaction_detail_replay()}</dt>
						<dd><code>{redaction.replayOf}</code></dd>
					</div>
				{/if}
			</dl>
		</div>
	</details>
</article>

<style>
	article,
	.details {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-1) var(--space-4);
	}

	h3 {
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	.meta {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	summary {
		inline-size: fit-content;
		color: var(--color-accent);
		font-size: var(--font-size-sm);
		cursor: pointer;
	}

	.details {
		gap: var(--space-4);
		margin-block-start: var(--space-3);
	}

	dl {
		display: grid;
		gap: var(--space-2);
		margin: 0;
	}

	.detail {
		display: grid;
		font-size: var(--font-size-sm);
	}

	dt {
		color: var(--color-text-muted);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}

	@media (width >= 40rem) {
		.detail {
			grid-template-columns: var(--size-settings-label) minmax(0, 1fr);
		}
	}
</style>
