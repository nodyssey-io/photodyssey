// What the context menu of the left panel offers, on a ref and on the heading of a section.

import { useQueryClient } from '@tanstack/react-query';
import { useIntl } from 'react-intl';
import { ContextMenu, type MenuAction, type MenuAt } from '../../components/ContextMenu';
import type { RefEntry, RefType } from '../../generated';
import type { ShownRef } from '../library/source';
import { useRefNavigation } from '../navigationTrail/RefNavigation';
import { useAnnotationCommands } from './annotationCommands';
import { refChildrenQuery } from './api';
import { childRefType } from './refCreation';
import { fullPathName } from './refLabels';
import { useRefTypes } from './useRefTypes';

export function RefMenu({ menu, onClose }: { menu: MenuAt<ShownRef>; onClose: () => void }) {
  const intl = useIntl();
  const commands = useAnnotationCommands();
  const navigation = useRefNavigation();
  const queryClient = useQueryClient();
  const { refTypes } = useRefTypes();
  // The tree shows what the admin routes answered.
  const ref = menu.value as RefEntry;

  const createInside = () => {
    const parent = { identifier: ref.identifier, path: fullPathName(ref) };
    const propose = (children: readonly RefEntry[]) => {
      const keys = refTypes.map((type) => type.key);
      commands.createRef({ refType: childRefType(ref.refType, children, keys), parent });
    };
    void queryClient.query(refChildrenQuery(ref.identifier)).then(
      ({ refs }) => {
        propose(refs);
      },
      () => {
        propose([]);
      },
    );
  };
  const actions: MenuAction[] = [
    { id: 'inside', label: intl.formatMessage({ id: 'menu.newInside' }), run: createInside },
    {
      id: 'share',
      label: intl.formatMessage({ id: 'menu.share' }),
      run: () => {
        commands.shareRef(ref);
      },
    },
    {
      id: 'edit',
      label: intl.formatMessage({ id: 'menu.edit' }),
      run: () => {
        commands.editRef(ref);
      },
    },
    {
      id: 'merge',
      label: intl.formatMessage({ id: 'header.merge' }),
      run: () => {
        commands.mergeRef(ref);
      },
    },
    {
      id: 'delete',
      label: intl.formatMessage({ id: 'menu.delete' }),
      run: () => {
        commands.deleteRef(ref);
      },
    },
  ];
  if (!navigation.filter.refs.includes(ref.identifier)) {
    actions.push({
      id: 'add',
      label: intl.formatMessage({ id: 'menu.addToView' }),
      run: () => {
        navigation.addStep(ref.identifier);
      },
    });
  }
  return (
    <ContextMenu
      label={intl.formatMessage({ id: 'menu.actionsFor' }, { name: ref.name })}
      at={menu}
      actions={actions}
      onClose={onClose}
    />
  );
}

export function SectionMenu({
  menu,
  onEditType,
  onClose,
}: {
  menu: MenuAt<RefType>;
  onEditType: () => void;
  onClose: () => void;
}) {
  const intl = useIntl();
  const commands = useAnnotationCommands();
  const { nameOf } = useRefTypes();
  const name = nameOf(menu.value.key);
  return (
    <ContextMenu
      label={intl.formatMessage({ id: 'menu.actionsFor' }, { name })}
      at={menu}
      actions={[
        {
          id: 'new',
          label: intl.formatMessage({ id: 'menu.newOfType' }, { name }),
          run: () => {
            commands.createRef({ refType: menu.value.key });
          },
        },
        { id: 'type', label: intl.formatMessage({ id: 'types.edit' }), run: onEditType },
      ]}
      onClose={onClose}
    />
  );
}
