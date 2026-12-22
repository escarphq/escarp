<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { MAX_PRESET_NAME_LENGTH } from '#lib/features/documents/limits.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import {
		countStylePresetUses,
		deleteStylePreset,
		readStylePresets,
		renameStylePreset
	} from './style-presets.ts';

	const { editor } = getStudioSession();

	const document = $derived(editor.store.committedDocument);
	const presets = $derived(readStylePresets(document));
	const uses = $derived(countStylePresetUses(document));
</script>

<PanelSection
	title={m.studio_style_presets_list_title()}
	badge={presets.length > 0 ? presets.length : undefined}
	note={m.studio_style_presets_note()}
>
	{#if presets.length === 0}
		<p class="empty">{m.studio_style_presets_empty()}</p>
	{:else}
		<ul class="presets">
			{#each presets as preset (preset.id)}
				<li class="preset">
					<TextField
						label={m.studio_style_presets_name_of({ name: preset.name })}
						value={preset.name}
						maxlength={MAX_PRESET_NAME_LENGTH}
						oncommit={(name: string) =>
							editor.store.commit(renameStylePreset(document, preset.id, name))}
					/>
					<IconButton
						icon={Trash2}
						label={m.studio_style_presets_delete({ name: preset.name })}
						size="sm"
						onclick={() => editor.store.commit(deleteStylePreset(document, preset.id))}
					/>
					<span class="uses">
						{m.studio_style_presets_uses({ count: uses.get(preset.id) ?? 0 })}
					</span>
				</li>
			{/each}
		</ul>
	{/if}
</PanelSection>

<style>
	.presets {
		display: grid;
		gap: var(--studio-gap-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.preset {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: center;
		gap: var(--studio-gap-2) var(--studio-gap-3);
	}

	.uses,
	.empty {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.uses {
		grid-column: 1 / -1;
	}

	.empty {
		margin: 0;
		line-height: var(--line-height-snug);
	}
</style>
