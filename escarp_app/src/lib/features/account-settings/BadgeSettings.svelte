<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import Button from '#lib/components/ui/Button.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import BadgeTile from '#lib/features/badges/BadgeTile.svelte';
	import NameWithBadges from '#lib/features/badges/NameWithBadges.svelte';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { loadOwnBadges, saveFeaturedBadges, type OwnBadges } from './api.ts';
	import { describeSettingsFailure } from './failures.ts';
	import { formatDate } from './format.ts';
	import LoadFailure from './LoadFailure.svelte';
	import SettingsPanel from './SettingsPanel.svelte';
	import StatusMessage from './StatusMessage.svelte';

	const session = getAccountSession();
	const hintId = $props.id();

	let owned = $state<OwnBadges | null>(null);
	let loadError = $state<string | null>(null);
	const selection = new SvelteSet<string>();
	let saving = $state(false);
	let failure = $state<string | null>(null);
	let confirmation = $state<string | null>(null);

	const savedSelection = $derived(
		new Set(
			owned?.badges
				.filter((badge) => badge.selectable && badge.shownWithName)
				.map((badge) => badge.id) ?? []
		)
	);
	const changed = $derived(
		selection.size !== savedSelection.size || [...selection].some((id) => !savedSelection.has(id))
	);
	const limit = $derived(owned?.featuredLimit ?? 0);
	const preview = $derived(
		owned?.badges.map((badge) => ({
			...badge,
			shownWithName: !badge.selectable || selection.has(badge.id)
		})) ?? []
	);

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadOwnBadges();
		if (!result.ok) {
			loadError = describeSettingsFailure(result.failure);
			return;
		}
		applyBadges(result.value);
	}

	function applyBadges(badges: OwnBadges) {
		owned = badges;
		selection.clear();
		for (const badge of badges.badges) {
			if (badge.selectable && badge.shownWithName) selection.add(badge.id);
		}
	}

	function toggle(badgeId: string, checked: boolean) {
		confirmation = null;
		if (checked) {
			selection.add(badgeId);
		} else {
			selection.delete(badgeId);
		}
	}

	async function save() {
		if (saving || !changed) return;
		saving = true;
		failure = null;
		confirmation = null;
		const result = await saveFeaturedBadges([...selection]);
		saving = false;
		if (result.ok) {
			applyBadges(result.value);
			confirmation = 'Your badge selection was saved.';
		} else {
			failure = describeSettingsFailure(result.failure);
		}
	}
</script>

<SettingsPanel
	title="Badges"
	description="Badges recognize roles and contributions. They are awarded by the Escarp team and grant no permissions."
>
	{#if loadError}
		<LoadFailure title="Your badges could not be loaded" message={loadError} onretry={load} />
	{:else if owned === null}
		<p class="muted" role="status">Loading your badges…</p>
	{:else if owned.badges.length === 0}
		<div class="empty">
			<p class="empty-title">You have no badges yet</p>
			<p class="muted">
				Badges are awarded for recognized roles and contributions. They cannot be requested and are
				never awarded automatically for edit counts.
			</p>
		</div>
	{:else}
		<div class="preview" aria-label="Preview of your name" role="group">
			<p class="preview-label">Preview</p>
			<div class="preview-name">
				<DefaultAvatar
					username={session.account?.username ?? ''}
					displayName={session.account?.displayName ?? ''}
				/>
				<NameWithBadges name={session.account?.displayName ?? ''} badges={preview} />
			</div>
		</div>

		{#if failure}
			<FormAlert title="Your selection was not saved" message={failure} />
		{/if}
		<StatusMessage message={confirmation} />

		<p id={hintId} class="muted">
			Choose up to {limit} badges to show next to your name. Official badges are always shown.
		</p>
		<ul class="badges">
			{#each owned.badges as badge (badge.id)}
				<li>
					<BadgeTile {badge}>
						{#snippet details()}
							{#if badge.awardedAt}
								Awarded <time datetime={badge.awardedAt}>{formatDate(badge.awardedAt)}</time>
							{:else}
								Assigned automatically to this account type
							{/if}
							{#if badge.expiresAt}
								· Expires <time datetime={badge.expiresAt}>{formatDate(badge.expiresAt)}</time>
							{/if}
						{/snippet}
						{#snippet control()}
							{#if badge.selectable}
								<label class="toggle">
									<input
										type="checkbox"
										checked={selection.has(badge.id)}
										disabled={!selection.has(badge.id) && selection.size >= limit}
										aria-describedby={hintId}
										onchange={(event) => toggle(badge.id, event.currentTarget.checked)}
									/>
									Show<span class="visually-hidden"> {badge.name} next to my name</span>
								</label>
							{:else}
								<span class="always">Always shown</span>
							{/if}
						{/snippet}
					</BadgeTile>
				</li>
			{/each}
		</ul>

		<div class="actions">
			<Button variant="primary" pending={saving} disabled={!changed && !saving} onclick={save}>
				{saving ? 'Saving…' : 'Save selection'}
			</Button>
		</div>
	{/if}
</SettingsPanel>

<style>
	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.empty {
		display: grid;
		gap: var(--space-1);
		padding: var(--space-5);
		border: var(--border-width-thin) dashed var(--color-border);
		border-radius: var(--radius-md);
	}

	.empty-title {
		font-weight: var(--font-weight-semibold);
	}

	.preview {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	.preview-label {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.preview-name {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		font-weight: var(--font-weight-semibold);
	}

	.badges {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	.badges li {
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.toggle {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
	}

	.toggle:has(input:disabled) {
		color: var(--color-text-muted);
		cursor: not-allowed;
	}

	.toggle input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}

	.always {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		white-space: nowrap;
	}

	.actions {
		display: flex;
	}
</style>
