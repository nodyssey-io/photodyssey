import js from '@eslint/js';
import formatjs from 'eslint-plugin-formatjs';
import jsxAccessibility from 'eslint-plugin-jsx-a11y';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import typescript from 'typescript-eslint';

const useLocalizationModule = 'Use the localization module: components never call Intl themselves.';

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
      'no-restricted-imports': [
        'error',
        {
          paths: [
            {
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
            },
          ],
        },
      ],
    },
  },
);
