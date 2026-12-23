// The left panel of admins: with what creates, edits and organises refs.

import { useState } from 'react';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import type { MenuAt } from '../../components/ContextMenu';
import { useAnnotationCommands } from '../refs/annotationCommands';
import { RefMenu, SectionMenu } from '../refs/RefMenu';
import type { RefMenus } from '../refs/refMenus';
import { RefTypeDialog, RefTypesDialog } from '../refs/RefTypeDialog';
import { useRefTypes } from '../refs/useRefTypes';
import { NavigationPanel } from './NavigationPanel';
import styles from './NavigationPanel.module.css';
import type { ShownRefType } from './source';

function AdminSectionMenu({
  menu,
  onClose,
}: {
  menu: MenuAt<ShownRefType> | null;
  onClose: () => void;
}) {
  const { find } = useRefTypes();
  const [editing, setEditing] = useState<string | null>(null);
  const edited = editing === null ? undefined : find(editing);
  const type = menu && find(menu.value.key);
  return (
    <>
      {menu && type && (
        <SectionMenu
          menu={{ ...menu, value: type }}
          onClose={onClose}
          onEditType={() => {
            setEditing(type.key);
          }}
        />
      )}
      {edited && (
        <RefTypeDialog
          refType={edited}
          onClose={() => {
            setEditing(null);
          }}
        />
      )}
    </>
  );
}

const menus: RefMenus = {
  ref: (menu, close) => <RefMenu menu={menu} onClose={close} />,
  section: (menu, close) => <AdminSectionMenu menu={menu} onClose={close} />,
};

function Actions() {
  const commands = useAnnotationCommands();
  const { refTypes } = useRefTypes();
  const [open, setOpen] = useState(false);
  if (refTypes.length === 0) return null;
  return (
    <>
      <div className={styles.actions}>
        <Button
          variant="quiet"
          onPress={() => {
            commands.createRef({});
          }}
        >
          <FormattedMessage id="refForm.create" />
        </Button>
        <Button
          variant="quiet"
          onPress={() => {
            setOpen(true);
          }}
        >
          <FormattedMessage id="types.title" />
        </Button>
      </div>
      {open && (
        <RefTypesDialog
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

export function AdminNavigationPanel(
  properties: Omit<Parameters<typeof NavigationPanel>[0], 'menus' | 'actions'>,
) {
  return <NavigationPanel {...properties} menus={menus} actions={<Actions />} />;
}
