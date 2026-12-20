<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadProfile, updateProfile, type OwnProfile } from './api.ts';
	import AvatarField from './AvatarField.svelte';
	import { describeSettingsFailure, isFailureCode } from './failures.ts';
	import LoadFailure from './LoadFailure.svelte';
	import ProfileConflict from './ProfileConflict.svelte';
	import {
		createProfileChanges,
		createProfileDraft,
		listChangedFields,
		listConflictingFields,
		rebaseProfileDraft,
		type ProfileDraft,
		type ProfileField
	} from './profile-draft.ts';
	import SettingsPanel from './SettingsPanel.svelte';
	import StatusMessage from './StatusMessage.svelte';
	import {
		BIOGRAPHY_MAX_LENGTH,
		countGraphemes,
		validateBiography,
		validateRequiredDisplayName
	} from './validation.ts';

	const DISPLAY_NAME_INPUT_LIMIT = 256;

	const session = getAccountSession();

	let saved = $state.raw<OwnProfile | null>(null);
	let loadError = $state<string | null>(null);
	let form = $state<HTMLFormElement>();
	let avatarField = $state<{ focus: () => void }>();
	let draft = $state<ProfileDraft>({ displayName: '', biography: '', avatar: null });
	let attempted = $state(false);
	let saving = $state(false);
	let serverErrors = $state<Partial<Record<ProfileField, string>>>({});
	let failure = $state<string | null>(null);
	let conflicts = $state.raw<readonly ProfileField[] | null>(null);
	let confirmation = $state<string | null>(null);

	const displayNameError = $derived(
		serverErrors.displayName ?? (attempted ? validateRequiredDisplayName(draft.displayName) : null)
	);
	const biographyError = $derived(
		serverErrors.biography ?? (attempted ? validateBiography(draft.biography) : null)
	);
	const biographyLength = $derived(countGraphemes(draft.biography.trim()));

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
		saved = result.value;
		draft = createProfileDraft(result.value);
	}

	function clearMessages() {
		serverErrors = {};
		failure = null;
		conflicts = null;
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
		const base = createProfileDraft(saved);
		const submitted = $state.snapshot(draft);
		if (listChangedFields(base, submitted).length === 0) {
			confirmation = m.profile_unchanged();
			return;
		}

		saving = true;
		const result = await updateProfile(saved.version, createProfileChanges(base, submitted));
		if (result.ok) {
			applySavedProfile(result.value, submitted);
		} else if (isFailureCode(result.failure, 'profile_conflict')) {
			await loadConflictingProfile(base);
		} else {
			await showFailure(result.failure);
		}
		saving = false;
	}

	function applySavedProfile(profile: OwnProfile, submitted: ProfileDraft) {
		attempted = false;
		draft = rebaseProfileDraft(draft, submitted, createProfileDraft(profile));
		saved = profile;
		if (session.account) {
			session.signedIn({ ...session.account, displayName: profile.displayName });
		}
		confirmation = m.profile_saved();
	}

	async function loadConflictingProfile(base: ProfileDraft) {
		const result = await loadProfile();
		if (!result.ok) {
			failure = m.profile_conflict_reload_failed();
			return;
		}
		const latest = createProfileDraft(result.value);
		conflicts = listConflictingFields(draft, base, latest);
		draft = rebaseProfileDraft(draft, base, latest);
		saved = result.value;
	}

	async function showFailure(cause: ApiFailure) {
		const code = cause.kind === 'error' ? cause.code : null;
		switch (code) {
			case 'invalid_display_name':
				serverErrors = { displayName: m.profile_display_name_not_allowed() };
				break;
			case 'invalid_biography':
				serverErrors = { biography: m.profile_biography_not_allowed() };
				break;
			case 'unavailable_media':
				serverErrors = { avatar: m.profile_avatar_unavailable() };
				break;
			case 'media_not_ready':
				serverErrors = { avatar: m.profile_avatar_not_ready() };
				break;
			case 'media_not_released':
				serverErrors = { avatar: m.profile_avatar_not_released() };
				break;
			default:
				failure = describeSettingsFailure(cause);
				return;
		}
		if (serverErrors.avatar) avatarField?.focus();
		else await focusFirstInvalidField(form);
	}

	function discardChanges() {
		if (saved === null) return;
		draft = createProfileDraft(saved);
		attempted = false;
		clearMessages();
		form?.querySelector('input')?.focus();
	}
</script>

<SettingsPanel title={m.profile_settings_title()} description={m.profile_settings_description()}>
	{#if loadError}
		<LoadFailure title={m.profile_settings_load_failed()} message={loadError} onretry={load} />
	{:else if saved === null}
		<p class="loading" role="status">{m.profile_settings_loading()}</p>
	{:else}
		<p class="public-link">
			<a href={resolve('/@[username]', { username: saved.username })}>{m.profile_view_public()}</a>
			<span class="username">@{saved.username}</span>
			{#if RHEMON_STUDIO_ENABLED}
				<a href={resolve('/studio/drafts/profile')}>{m.profile_design_page()}</a>
			{/if}
		</p>

		<form method="post" novalidate aria-busy={saving} bind:this={form} onsubmit={submit}>
			{#if failure}
				<FormAlert title={m.profile_save_failed()} message={failure} />
			{/if}
			{#if conflicts}
				<ProfileConflict {conflicts} current={saved} ondiscard={discardChanges} />
			{/if}
			<StatusMessage message={confirmation} />

			<AvatarField
				bind:this={avatarField}
				defaultColor={saved.defaultAvatarColor}
				bind:avatar={draft.avatar}
				error={serverErrors.avatar ?? null}
				onchange={() => (serverErrors.avatar = undefined)}
			/>
			<TextField
				label={m.profile_display_name_label()}
				name="display_name"
				bind:value={draft.displayName}
				oninput={() => (serverErrors.displayName = undefined)}
				error={displayNameError ?? undefined}
				hint={m.profile_display_name_hint()}
				autocomplete="nickname"
				maxlength={DISPLAY_NAME_INPUT_LIMIT}
				required
			/>
			<TextArea
				label={m.profile_biography_label()}
				name="biography"
				bind:value={draft.biography}
				oninput={() => (serverErrors.biography = undefined)}
				error={biographyError ?? undefined}
				hint={m.profile_biography_hint({ limit: BIOGRAPHY_MAX_LENGTH, used: biographyLength })}
				rows={4}
			/>

			<div class="actions">
				<Button type="submit" variant="primary" pending={saving}>
					{saving ? m.profile_saving() : m.profile_save()}
				</Button>
			</div>
		</form>
	{/if}
</SettingsPanel>

<style>
	.loading,
	.username {
		color: var(--color-text-muted);
	}

	.loading,
	.public-link {
		font-size: var(--font-size-sm);
	}

	.public-link {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
	}
</style>
