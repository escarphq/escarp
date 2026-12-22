<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import StateMark from '../StateMark.svelte';
	import { isRevocable, type Invitation } from './api.ts';
	import { describeInvitationKind, describeInvitationStatus } from './labels.ts';

	interface Props {
		invitation: Invitation;
		onrevoke: () => void;
	}

	let { invitation, onrevoke }: Props = $props();

	const EMPHASIZED_STATUSES = ['pending_verification', 'revoked'];

	const access = getConsoleAccess();
	const canOpenAccounts = $derived(
		access.sections.some((section) => section.route === '/console/accounts')
	);
</script>

<div class="entry">
	<div class="summary">
		<p class="title">
			<span class="kind">{describeInvitationKind(invitation.kind)}</span>
			{#if invitation.email}
				<span class="email">{invitation.email}</span>
			{/if}
			<StateMark
				label={describeInvitationStatus(invitation.status)}
				emphasized={EMPHASIZED_STATUSES.includes(invitation.status)}
			/>
		</p>
		{#if isRevocable(invitation)}
			<Button onclick={onrevoke}>{m.console_invitations_revoke()}</Button>
		{/if}
	</div>
	{#if invitation.note}
		<p class="note" dir="auto">{invitation.note}</p>
	{/if}
	<dl>
		<div>
			<dt>{m.console_invitations_created()}</dt>
			<dd>
				{formatRecordTime(invitation.createdAt)}
				{#if invitation.createdBy}
					· {invitation.createdBy.username}
				{:else}
					· {m.console_invitations_creator_unknown()}
				{/if}
			</dd>
		</div>
		<div>
			<dt>{m.console_invitations_expires()}</dt>
			<dd>
				{invitation.expiresAt
					? formatRecordTime(invitation.expiresAt)
					: m.console_invitations_never_expires()}
			</dd>
		</div>
		{#if invitation.redeemedAt}
			<div>
				<dt>{m.console_invitations_redeemed()}</dt>
				<dd>
					{formatRecordTime(invitation.redeemedAt)}
					{#if invitation.account && canOpenAccounts}
						·
						<a
							href={resolve('/console/accounts/[username]', {
								username: invitation.account.username
							})}
						>
							{invitation.account.username}
						</a>
					{:else if invitation.account}
						· {invitation.account.username}
					{/if}
				</dd>
			</div>
		{/if}
		{#if invitation.revokedAt}
			<div>
				<dt>{m.console_invitations_revoked()}</dt>
				<dd>
					{formatRecordTime(invitation.revokedAt)}
					{#if invitation.revokedBy}
						· {invitation.revokedBy.username}
					{/if}
				</dd>
			</div>
		{/if}
		{#if invitation.personalDataErasedAt}
			<div>
				<dt>{m.console_invitations_erased()}</dt>
				<dd>{formatRecordTime(invitation.personalDataErasedAt)}</dd>
			</div>
		{/if}
	</dl>
</div>

<style>
	.entry {
		display: grid;
		gap: var(--space-2);
	}

	.summary {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
	}

	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.kind {
		font-weight: var(--font-weight-medium);
	}

	.note {
		max-inline-size: var(--measure-reading);
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}
</style>
