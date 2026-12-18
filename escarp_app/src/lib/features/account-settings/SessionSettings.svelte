<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Monitor, Smartphone } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { loadSessions, revokeOtherSessions, revokeSession, type SessionDetails } from './api.ts';
	import { describeSettingsFailure, isFailureCode } from './failures.ts';
	import { formatDateTime } from './format.ts';
	import LoadFailure from './LoadFailure.svelte';
	import SettingsPanel from './SettingsPanel.svelte';
	import StatusMessage from './StatusMessage.svelte';
	import { describeUserAgent } from './user-agent.ts';

	const MOBILE_USER_AGENT = /Mobile|Android|iPhone|iPad/;

	let sessions = $state<SessionDetails[] | null>(null);
	let loadError = $state<string | null>(null);
	let revoking = $state<string | null>(null);
	let confirmingOthers = $state(false);
	let revokingOthers = $state(false);
	let failure = $state<string | null>(null);
	let announcement = $state<string | null>(null);

	const otherSessions = $derived(sessions?.filter((session) => !session.current) ?? []);

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadSessions();
		if (result.ok) {
			sessions = result.value.toSorted(
				(first, second) => Number(second.current) - Number(first.current)
			);
		} else {
			loadError = describeSettingsFailure(result.failure);
		}
	}

	async function revoke(session: SessionDetails) {
		if (revoking !== null || revokingOthers) return;
		revoking = session.id;
		failure = null;
		announcement = null;
		const result = await revokeSession(session.id);
		revoking = null;
		if (result.ok || isFailureCode(result.failure, 'not_found')) {
			sessions = sessions?.filter((candidate) => candidate.id !== session.id) ?? null;
			announcement = `Signed out of ${describeUserAgent(session.userAgent)}.`;
			return;
		}
		failure = describeSettingsFailure(result.failure);
	}

	async function revokeOthers() {
		if (revokingOthers) return;
		revokingOthers = true;
		failure = null;
		announcement = null;
		const result = await revokeOtherSessions();
		revokingOthers = false;
		confirmingOthers = false;
		if (!result.ok) {
			failure = describeSettingsFailure(result.failure);
			return;
		}
		sessions = sessions?.filter((session) => session.current) ?? null;
		announcement =
			result.value === 1
				? 'Signed out of 1 other session.'
				: `Signed out of ${result.value} other sessions.`;
	}
</script>

<SettingsPanel
	title="Sessions"
	description="Devices and browsers that are signed in to your account. Sign out of any you do not recognize."
>
	{#if loadError}
		<LoadFailure title="Your sessions could not be loaded" message={loadError} onretry={load} />
	{:else if sessions === null}
		<p class="muted" role="status">Loading your sessions…</p>
	{:else}
		{#if failure}
			<FormAlert title="The session was not signed out" message={failure} />
		{/if}
		<StatusMessage message={announcement} />

		<ul class="sessions">
			{#each sessions as session (session.id)}
				{@const Icon = MOBILE_USER_AGENT.test(session.userAgent ?? '') ? Smartphone : Monitor}
				<li class="session">
					<Icon class="session-icon" aria-hidden="true" />
					<div class="session-text">
						<p class="device">
							{describeUserAgent(session.userAgent)}
							{#if session.current}
								<span class="current">This device</span>
							{/if}
						</p>
						<p class="muted">
							Last active <time datetime={session.lastSeenAt}>
								{formatDateTime(session.lastSeenAt)}
							</time>
							· Signed in
							<time datetime={session.createdAt}>{formatDateTime(session.createdAt)}</time>
						</p>
					</div>
					{#if !session.current}
						<Button
							variant="secondary"
							pending={revoking === session.id}
							onclick={() => revoke(session)}
						>
							Sign out<span class="visually-hidden">
								of {describeUserAgent(session.userAgent)}
							</span>
						</Button>
					{/if}
				</li>
			{/each}
		</ul>

		{#if otherSessions.length > 0}
			<div class="bulk">
				{#if confirmingOthers}
					<p>
						Sign out of {otherSessions.length === 1
							? '1 other session'
							: `${otherSessions.length} other sessions`}? This device stays signed in.
					</p>
					<div class="bulk-actions">
						<Button variant="primary" pending={revokingOthers} onclick={revokeOthers}>
							{revokingOthers ? 'Signing out…' : 'Sign out of other sessions'}
						</Button>
						<Button variant="quiet" onclick={() => (confirmingOthers = false)}>Cancel</Button>
					</div>
				{:else}
					<Button onclick={() => (confirmingOthers = true)}>Sign out of all other sessions</Button>
				{/if}
			</div>
		{:else}
			<p class="muted">No other devices are signed in.</p>
		{/if}
	{/if}
</SettingsPanel>

<style>
	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.sessions {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	.session {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		gap: var(--space-3);
		align-items: center;
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.session :global(.session-icon) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
		color: var(--color-text-muted);
	}

	.session-text {
		display: grid;
		gap: var(--space-1);
	}

	.device {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-2);
		font-weight: var(--font-weight-medium);
	}

	.current {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-success);
		border-radius: var(--radius-full);
		color: var(--color-success);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
	}

	.bulk {
		display: grid;
		gap: var(--space-3);
		justify-items: start;
	}

	.bulk-actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
