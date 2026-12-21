<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { ChevronDown } from '@lucide/svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeAuditAction, describeTargetType, isKnownAuditAction } from './actions.ts';
	import type { AuditEntry } from './api.ts';
	import { findAuditSubjectName, listAuditDetails } from './details.ts';
	import { formatRecordTime } from './format.ts';

	interface Props {
		entries: readonly AuditEntry[];
	}

	let { entries }: Props = $props();

	const id = $props.id();
	const expanded = new SvelteSet<string>();

	function toggle(entryId: string) {
		if (!expanded.delete(entryId)) expanded.add(entryId);
	}
</script>

{#snippet label(text: string)}
	<span class="label" aria-hidden="true">{text}</span>
{/snippet}

<table aria-label={m.console_audit_entries()}>
	<thead>
		<tr>
			<th scope="col">{m.console_audit_time()}</th>
			<th scope="col">{m.console_audit_action()}</th>
			<th scope="col">{m.console_audit_actor_column()}</th>
			<th scope="col">{m.console_audit_target()}</th>
			<th scope="col"><span class="visually-hidden">{m.console_audit_details()}</span></th>
		</tr>
	</thead>
	{#each entries as entry (entry.id)}
		{@const open = expanded.has(entry.id)}
		{@const name = findAuditSubjectName(entry.details)}
		{@const details = listAuditDetails(entry.details)}
		{@const action = describeAuditAction(entry.action)}
		<tbody>
			<tr class="entry">
				<td class="time">
					{@render label(m.console_audit_time())}
					<time datetime={entry.occurredAt}>{formatRecordTime(entry.occurredAt)}</time>
				</td>
				<td>
					{@render label(m.console_audit_action())}
					<div>
						{#if isKnownAuditAction(entry.action)}
							<span class="action">{action}</span>
						{:else}
							<code>{action}</code>
						{/if}
						{#if name !== null}
							<bdi class="name" lang="">{name}</bdi>
						{/if}
					</div>
				</td>
				<td>
					{@render label(m.console_audit_actor_column())}
					{#if entry.actor === null}
						<span>{m.console_audit_actor_server()}</span>
					{:else if entry.actor.username !== null}
						<ProfileLink username={entry.actor.username} />
					{:else}
						<div>
							{m.console_audit_actor_deleted()}
							<code class="identifier">{entry.actor.id}</code>
						</div>
					{/if}
				</td>
				<td>
					{@render label(m.console_audit_target())}
					<div>
						<span class="type">{describeTargetType(entry.target.type)}</span>
						{#if entry.target.username !== null}
							<ProfileLink username={entry.target.username} />
						{:else if entry.target.type === 'article'}
							<a class="identifier" href={resolveArticlePath({ slug: entry.target.id })}>
								{entry.target.id}
							</a>
						{:else}
							<code class="identifier">{entry.target.id}</code>
						{/if}
					</div>
				</td>
				<td class="toggle">
					{#if details.length > 0}
						<button
							type="button"
							aria-expanded={open}
							aria-controls={open ? `${id}-${entry.id}` : undefined}
							onclick={() => toggle(entry.id)}
						>
							<ChevronDown aria-hidden="true" />
							{m.console_audit_details()}
							<span class="visually-hidden">{action}, {formatRecordTime(entry.occurredAt)}</span>
						</button>
					{/if}
				</td>
			</tr>
			{#if open}
				<tr class="details" id="{id}-{entry.id}">
					<td colspan="5">
						<dl>
							{#each details as detail (detail.key)}
								<div>
									<dt>
										{#if detail.known}
											{detail.label}
										{:else}
											<code>{detail.label}</code>
										{/if}
									</dt>
									<dd>
										{#if detail.known}
											<bdi lang="">{detail.value}</bdi>
										{:else}
											<code>{detail.value}</code>
										{/if}
									</dd>
								</div>
							{/each}
							<div>
								<dt>{m.console_audit_entry_id()}</dt>
								<dd><code>{entry.id}</code></dd>
							</div>
						</dl>
					</td>
				</tr>
			{/if}
		</tbody>
	{/each}
</table>

<style>
	table,
	tbody,
	tr,
	td {
		display: block;
	}

	table {
		inline-size: 100%;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		border-collapse: collapse;
		font-size: var(--font-size-sm);
	}

	thead {
		position: absolute;
		inline-size: 1px;
		block-size: 1px;
		overflow: hidden;
		clip-path: inset(50%);
	}

	tbody {
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.entry {
		display: grid;
		gap: var(--space-2);
	}

	.entry td {
		display: grid;
		grid-template-columns: var(--size-thumbnail) minmax(0, 1fr);
		gap: var(--space-3);
	}

	td {
		padding: 0;
		overflow-wrap: anywhere;
	}

	.label,
	.type {
		color: var(--color-text-muted);
	}

	.action {
		font-weight: var(--font-weight-medium);
	}

	.name,
	.identifier,
	.type {
		display: block;
	}

	.name {
		color: var(--color-text-muted);
	}

	.identifier {
		font-size: var(--font-size-xs);
	}

	button {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		justify-self: start;
		min-block-size: var(--size-control-sm);
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		cursor: pointer;
	}

	button :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		transition: rotate var(--duration-fast) var(--easing-standard);
	}

	button[aria-expanded='true'] :global(svg) {
		rotate: 180deg;
	}

	.entry .toggle {
		grid-template-columns: minmax(0, 1fr);
	}

	.details {
		margin-block-start: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	dl {
		display: grid;
		gap: var(--space-2);
		margin: 0;
	}

	dl > div {
		display: grid;
	}

	dt {
		color: var(--color-text-muted);
	}

	dd {
		margin: 0;
	}

	@media (width >= 64rem) {
		table {
			display: table;
		}

		thead {
			position: static;
			display: table-header-group;
			inline-size: auto;
			block-size: auto;
			overflow: visible;
			clip-path: none;
		}

		tbody {
			display: table-row-group;
		}

		tr,
		.entry {
			display: table-row;
		}

		th,
		td,
		.entry td {
			display: table-cell;
			padding: var(--space-3) var(--space-4) var(--space-3) 0;
			text-align: start;
			vertical-align: top;
		}

		th {
			padding-block: var(--space-2);
			color: var(--color-text-muted);
			font-weight: var(--font-weight-medium);
		}

		tbody {
			border-block-start: var(--border-width-thin) solid var(--color-border);
		}

		.label {
			display: none;
		}

		.time {
			white-space: nowrap;
		}

		.entry .toggle {
			padding-inline-end: 0;
			white-space: nowrap;
		}

		.toggle button {
			min-block-size: 0;
		}

		.details td {
			padding: var(--space-3) var(--space-4);
		}

		dl > div {
			grid-template-columns: var(--size-footer-statement) minmax(0, 1fr);
			gap: var(--space-4);
		}
	}
</style>
