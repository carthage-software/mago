<?php

declare(strict_types=1);

/**
 * @param list<string> $columns
 *
 * @return list<string>
 */
function issue_2808_remove_registry(array $columns): array
{
    if (in_array('registry', $columns, strict: true)) {
        $key = array_search('registry', $columns, strict: true);
        unset($columns[$key]);
    }

    return array_values($columns);
}

/**
 * @param list<string> $columns
 */
function issue_2808_variable_needle(array $columns, string $needle): int
{
    if (in_array($needle, $columns, true)) {
        return array_search($needle, $columns, true);
    }

    return -1;
}

/**
 * @param list<string> $columns
 */
function issue_2808_haystack_changed(array $columns, int $index): int
{
    if (in_array('registry', $columns, true)) {
        unset($columns[$index]);

        return array_search('registry', $columns, true);
    }

    return -1;
}

/**
 * @param list<string> $columns
 */
function issue_2808_loose_does_not_prove_strict(array $columns): int
{
    if (in_array('registry', $columns)) {
        return array_search('registry', $columns, true);
    }

    return -1;
}
