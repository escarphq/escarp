<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { DISPLAY_NAME_MAX_LENGTH } from '#lib/features/auth/validation.ts';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadProfile, updateProfile, type OwnProfile } from './api.ts';
	import { describeSettingsFailure, isFailureCode } from './failures.ts';
	import LoadFailure from './LoadFailure.svelte';
	import SettingsPanel from './SettingsPanel.svelte';
	import StatusMessage from './StatusMessage.svelte';
	import {
		BIOGRAPHY_MAX_LENGTH,
		countGraphemes,
		validateBiography,
		validateRequiredDisplayName
	} from './validation.ts';

	const session = getAccountSession();

	let saved = $state<OwnProfile | null>(null);
	let loadError = $state<string | null>(null);
	let form = $state<HTMLFormElement>();
	let displayName = $state('');
	let biography = $state('');
	let attempted = $state(false);
	let saving = $state(false);
	let serverDisplayNameError = $state<string | null>(null);
	let serverBiographyError = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let confirmation = $state<string | null>(null);

	const username = $derived(session.account?.username ?? '');
	const displayNameError = $derived(
		serverDisplayNameError ?? (attempted ? validateRequiredDisplayName(displayName) : null)
	);
	const biographyError = $derived(
		serverBiographyError ?? (attempted ? validateBiography(biography) : null)
	);
	const biographyLength = $derived(countGraphemes(biography.trim()));

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadProfile();
		if (!result.ok) {
			loadError = describeSettingsFailure(result.failure);
			return;
		}
		applyProfile(result.value);
	}

	function applyProfile(profile: OwnProfile) {
		saved = profile;
		displayName = profile.displayName;
		biography = profile.biography;
	}

	function clearMessages() {
		serverDisplayNameError = null;
		serverBiographyError = null;
		failure = null;
		confirmation = null;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (saving || saved === null) return;

		attempted = true;
		clearMessages();
		if (displayNameError || biographyError) {
			await focusFirstInvalidField(form);
			return;
		}
		const changes = {
			displayName: displayName.trim() === saved.displayName ? undefined : displayName,
			biography: biography.trim() === saved.biography ? undefined : biography
		};
		if (changes.displayName === undefined && changes.biography === undefined) {
			confirmation = m.settings_profile_unchanged();
			return;
		}

		saving = true;
		const result = await updateProfile(changes);
		saving = false;

		if (result.ok) {
			attempted = false;
			applyProfile(result.value);
			if (session.account) {
				session.signedIn({ ...session.account, displayName: result.value.displayName });
			}
			confirmation = m.settings_profile_saved();
			return;
		}
		if (isFailureCode(result.failure, 'invalid_display_name')) {
			serverDisplayNameError = m.settings_profile_display_name_invalid();
		} else if (isFailureCode(result.failure, 'invalid_biography')) {
			serverBiographyError = m.settings_profile_biography_invalid();
		} else {
			failure = describeSettingsFailure(result.failure);
			return;
		}
		await focusFirstInvalidField(form);
	}
</script>

<SettingsPanel title={m.settings_profile_title()} description={m.settings_profile_description()}>
	{#if loadError}
		<LoadFailure title={m.settings_profile_load_failed()} message={loadError} onretry={load} />
	{:else if saved === null}
		<p class="loading" role="status">{m.settings_profile_loading()}</p>
	{:else}
		<div class="identity">
			<DefaultAvatar {username} displayName={displayName || saved.displayName} size="large" />
			<div class="identity-text">
				<p class="identity-name">{displayName.trim() || saved.displayName}</p>
				<p class="identity-username">@{username}</p>
			</div>
		</div>
		<p class="avatar-note">
			{m.settings_profile_avatar_note()}
		</p>

		<form method="post" novalidate aria-busy={saving} bind:this={form} onsubmit={submit}>
			{#if failure}
				<FormAlert title={m.settings_profile_save_failed()} message={failure} />
			{/if}
			<StatusMessage message={confirmation} />

			<TextField
				label={m.settings_profile_display_name()}
				name="display_name"
				bind:value={displayName}
				oninput={() => (serverDisplayNameError = null)}
				error={displayNameError ?? undefined}
				hint={m.settings_profile_display_name_hint({ max: DISPLAY_NAME_MAX_LENGTH })}
				autocomplete="nickname"
				maxlength={256}
				required
			/>
			<TextArea
				label={m.settings_profile_biography()}
				name="biography"
				bind:value={biography}
				oninput={() => (serverBiographyError = null)}
				error={biographyError ?? undefined}
				hint={m.settings_profile_biography_hint({
					max: BIOGRAPHY_MAX_LENGTH,
					length: biographyLength
				})}
				rows={4}
			/>

			<div class="actions">
				<Button type="submit" variant="primary" pending={saving}>
					{saving ? m.common_saving() : m.settings_profile_save()}
				</Button>
			</div>
		</form>
	{/if}
</SettingsPanel>

<style>
	.loading,
	.avatar-note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.identity {
		display: flex;
		align-items: center;
		gap: var(--space-4);
	}

	.identity-text {
		display: grid;
		min-inline-size: 0;
	}

	.identity-name {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.identity-username {
		color: var(--color-text-muted);
	}

	.avatar-note {
		margin-block-start: calc(-1 * var(--space-3));
	}

	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
	}
</style>
