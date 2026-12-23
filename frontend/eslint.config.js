import js from '@eslint/js';
import formatjs from 'eslint-plugin-formatjs';
import jsxAccessibility from 'eslint-plugin-jsx-a11y';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import typescript from 'typescript-eslint';

const useLocalizationModule = 'Use the localization module: components never call Intl themselves.';

// Dates and names are formatted by the localization module only.
const intlDates = {
  name: 'react-intl',
  importNames: [
    'FormattedDate',
    'FormattedDateParts',
    'FormattedDateTimeRange',
    'FormattedDisplayName',
    'FormattedRelativeTime',
    'FormattedTime',
    'FormattedTimeParts',
  ],
  message: useLocalizationModule,
};

// What only admins have, in folders whose other modules guests share.
const adminLibraryModules = [
  'api',
  'adminSource',
  'AdminNavigationPanel',
  'InformationPanel',
  'LibraryScreen',
  'useDisplay',
  'useListing',
  'useGridActions',
];
const adminRefModules = [
  'api',
  'operations',
  'useAnnotations',
  'useRefTypes',
  'useAccount',
  'annotationCommands',
  '\\w*Dialog',
  'RemoveRefDialogs',
  'RefHeader',
  'RefMenu',
  'RefPicker',
  'RefFields',
  'RefCreationForm',
  'MediaRefs',
  'SelectionRefs',
  'ViewSummary',
  'OperationNotice',
];

export default typescript.config(
  { ignores: ['dist/', 'source/generated/', 'playwright-report/', 'test-results/'] },
  js.configs.recommended,
  typescript.configs.strictTypeChecked,
  {
    languageOptions: {
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
    rules: {
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
    },
  },
  { files: ['**/*.js'], extends: [typescript.configs.disableTypeChecked] },
  {
    files: ['*.{js,ts}', 'scripts/**', 'end-to-end/**'],
    languageOptions: { globals: globals.node },
  },
  {
    files: ['source/**/*.{ts,tsx}', 'testing/**/*.{ts,tsx}'],
    extends: [reactHooks.configs.flat.recommended, jsxAccessibility.flatConfigs.strict],
    languageOptions: { globals: globals.browser },
    plugins: { formatjs },
    rules: {
      'formatjs/no-literal-string-in-jsx': [
        'error',
        {
          props: {
            include: [
              ['*', '(label|description|errorMessage|title|placeholder|alt)'],
              ['*', 'aria-{label,description,roledescription,valuetext,placeholder}'],
            ],
          },
        },
      ],
      'formatjs/enforce-id': 'off',
      'formatjs/no-invalid-icu': 'error',
    },
  },
  {
    files: ['source/**/*.{ts,tsx}'],
    ignores: ['source/localization/**', '**/*.test.{ts,tsx}'],
    rules: {
      'no-restricted-globals': ['error', { name: 'Intl', message: useLocalizationModule }],
      'no-restricted-syntax': [
        'error',
        {
          selector: 'MemberExpression[property.name=/^toLocale(Date|Time)?String$/]',
          message: useLocalizationModule,
        },
        {
          selector: 'MemberExpression[object.name=/^(window|globalThis)$/][property.name="Intl"]',
          message: useLocalizationModule,
        },
        {
          selector:
            'CallExpression[callee.property.name=/^format(Date|Time|RelativeTime|DateTimeRange|DisplayName|DateToParts|TimeToParts)$/]',
          message: useLocalizationModule,
        },
      ],
      'no-restricted-imports': ['error', { paths: [intlDates] }],
    },
  },
  {
    // The guest's application holds nothing of the admin's (a build check looks further). A rule
    // given again replaces the earlier one: what holds everywhere is repeated here.
    files: ['source/guest/**/*.{ts,tsx}'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          paths: [intlDates],
          // Regular expressions: the `group` form reads gitignore syntax, which has no braces.
          patterns: [
            '/(application|features/(account|sourceDirectories|shareLinks))(/|$)',
            '/features/captions/(?!AnnotatedTextView$)',
            `/features/library/(${adminLibraryModules.join('|')})$`,
            `/features/refs/(${adminRefModules.join('|')})$`,
          ].map((regex) => ({ regex, message: 'Guests get no admin feature.' })),
        },
      ],
    },
  },
);
