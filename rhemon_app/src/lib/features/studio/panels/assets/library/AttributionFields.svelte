<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		ATTRIBUTION_LIMITS,
		findAttributionField,
		type AttributionField,
		type LibraryMedia
	} from '#lib/features/media/library-api.ts';
	import { findLicense, MEDIA_LICENSES } from '#lib/features/media/licenses.ts';
	import { hasCode, readDetail } from '../../../drafts/failures.ts';
	import { describeInvalidField, describeMediaFailure } from '../../../media/messages.ts';
	import { getStudioSession } from '../../../session/studio-session.svelte.ts';
	import DialogField from '../../../ui/DialogField.svelte';
	import SelectField from '../../../ui/SelectField.svelte';

	interface Props {
		media: LibraryMedia;
	}

	const LICENSE_OPTIONS = [
		{ value: '', label: m.studio_attribution_no_license() },
		...MEDIA_LICENSES.map(({ key, label }) => ({ value: key, label }))
	];

	let { media }: Props = $props();

	const { store } = getStudioSession().media;

	const drafts = $state<Partial<Record<AttributionField, string>>>({});
	const errors = $state<Partial<Record<AttributionField, string>>>({});

	const stored = $derived<Record<AttributionField, string>>({
		description: media.attribution.description,
		creator: media.attribution.creator,
		sourceUrl: media.attribution.sourceUrl ?? '',
		license: media.attribution.license ?? ''
	});
	const requirement = $derived(findLicense(drafts.license ?? stored.license)?.requires);

	function read(field: AttributionField): string {
		return drafts[field] ?? stored[field];
	}

	function change(field: AttributionField, value: string) {
		drafts[field] = value;
		errors[field] = undefined;
	}

	async function save(field: AttributionField) {
		const draft = drafts[field];
		if (draft === undefined) return;
		const value = draft.trim();
		if (value === stored[field]) {
			drafts[field] = undefined;
			return;
		}
		const outcome = await store.updateAttribution(media.id, { [field]: value });
		if (drafts[field] !== draft) return;
		if (outcome.ok) {
			drafts[field] = undefined;
			return;
		}
		const { failure } = outcome;
		const invalid =
			hasCode(failure, 'invalid_attribution') &&
			findAttributionField(readDetail(failure, 'field')) === field;
		errors[field] = invalid ? describeInvalidField(field) : describeMediaFailure(failure);
	}
</script>

<DialogField
	label={m.studio_attribution_description()}
	multiline
	maxlength={ATTRIBUTION_LIMITS.description}
	hint={m.studio_attribution_description_hint()}
	error={errors.description}
	bind:value={() => read('description'), (value) => change('description', value)}
	onblur={() => void save('description')}
/>
<DialogField
	label={requirement === 'creator'
		? m.studio_attribution_creator_required()
		: m.studio_attribution_creator()}
	maxlength={ATTRIBUTION_LIMITS.creator}
	error={errors.creator}
	bind:value={() => read('creator'), (value) => change('creator', value)}
	onblur={() => void save('creator')}
/>
<DialogField
	label={requirement === 'sourceUrl'
		? m.studio_attribution_source_required()
		: m.studio_attribution_source()}
	type="url"
	placeholder="https://"
	maxlength={ATTRIBUTION_LIMITS.sourceUrl}
	error={errors.sourceUrl}
	bind:value={() => read('sourceUrl'), (value) => change('sourceUrl', value)}
	onblur={() => void save('sourceUrl')}
/>
<SelectField
	label={m.studio_attribution_license()}
	options={LICENSE_OPTIONS}
	value={read('license')}
	error={errors.license}
	onchange={(value: string) => {
		change('license', value);
		void save('license');
	}}
/>
