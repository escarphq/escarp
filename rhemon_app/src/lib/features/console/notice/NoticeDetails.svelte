<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatDateTime, formatZonedDateTime } from '#lib/features/account-settings/format.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { IdentityReference } from '../identities/api.ts';
	import type { NoticeRecord } from './record.ts';

	interface Props {
		record: NoticeRecord;
		reasonLabel: string;
		endedLabel: string;
		endNote?: string | null;
	}

	let { record, reasonLabel, endedLabel, endNote = null }: Props = $props();
</script>

{#snippet moment(timestamp: string, actor: IdentityReference | null)}
	{#if actor}
		<InlineMessage
			message={(date: string, name: string) => m.console_notice_moment({ date, name })}
		>
			<time datetime={timestamp}>{formatDateTime(timestamp)}</time>
			{#snippet second()}<ProfileLink username={actor.username} />{/snippet}
		</InlineMessage>
	{:else}
		<time datetime={timestamp}>{formatDateTime(timestamp)}</time>
	{/if}
{/snippet}

<dl>
	<div class="wide">
		<dt>{reasonLabel}</dt>
		<dd class="statement" dir="auto">{record.reason}</dd>
	</div>
	<div>
		<dt>{m.console_notice_started()}</dt>
		<dd>{@render moment(record.createdAt, record.createdBy)}</dd>
	</div>
	{#if record.endedAt}
		<div>
			<dt>{endedLabel}</dt>
			<dd>{@render moment(record.endedAt, record.endedBy)}</dd>
		</div>
	{:else}
		<div>
			<dt>{m.console_notice_end()}</dt>
			<dd>
				{#if record.expiresAt}
					<time datetime={record.expiresAt}>{formatZonedDateTime(record.expiresAt)}</time>
				{:else}
					{m.console_notice_no_end()}
				{/if}
			</dd>
		</div>
	{/if}
	{#if record.internalNote}
		<div class="wide internal">
			<dt>{m.console_notice_internal()}</dt>
			<dd class="statement" dir="auto">{record.internalNote}</dd>
		</div>
	{/if}
	{#if endNote}
		<div class="wide internal">
			<dt>{m.console_notice_internal_end()}</dt>
			<dd class="statement" dir="auto">{endNote}</dd>
		</div>
	{/if}
</dl>

<style>
	dl {
		display: grid;
		gap: var(--space-3) var(--space-5);
		margin: 0;
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: grid;
		gap: var(--space-1);
		align-content: start;
		min-inline-size: 0;
	}

	dt {
		color: var(--color-text-muted);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}

	.statement {
		max-inline-size: var(--measure-reading);
		white-space: pre-line;
	}

	.internal {
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-border);
	}

	@media (width >= 48rem) {
		dl {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.wide {
			grid-column: 1 / -1;
		}
	}
</style>
