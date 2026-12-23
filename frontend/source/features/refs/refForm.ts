// What the edit dialog of a ref holds. Changes not saved are kept until saved or given up, so
// that a failure or an ended session does not lose them.

import type { RefDetail } from '../../generated';
import { parentValue, type ParentValue } from './RefFields';

export interface Cover {
  identifier: string;
  imageVersion: string;
}

export interface RefForm {
  revision: number;
  refType: string;
  name: string;
  parent: ParentValue;
  aliases: string[];
  description: string;
  cover: Cover | null;
}

export function formOf(ref: RefDetail): RefForm {
  const parent = ref.ancestors.at(-1);
  return {
    revision: ref.revision,
    refType: ref.refType,
    name: ref.name,
    parent: parentValue(
      parent
        ? {
            identifier: parent.identifier,
            path: ref.ancestors.map((each) => each.name).join(' / '),
          }
        : null,
    ),
    aliases: [...ref.aliases],
    description: ref.description.raw,
    cover: ref.cover
      ? { identifier: ref.cover.identifier, imageVersion: ref.cover.imageVersion }
      : null,
  };
}

/** What the server is sent, which is also what tells whether anything changed. */
export function changeOf(form: RefForm) {
  return {
    revision: form.revision,
    refType: form.refType,
    name: form.name,
    parent: form.parent.parent?.identifier ?? null,
    aliases: form.aliases.map((alias) => alias.trim()).filter(Boolean),
    description: form.description,
    cover: form.cover?.identifier ?? null,
  };
}

export const unsavedForms = new Map<string, { form: RefForm; initial: RefForm }>();
