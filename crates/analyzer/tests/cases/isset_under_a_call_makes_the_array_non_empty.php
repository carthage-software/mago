<?php

declare(strict_types=1);

function isset_under_call_key(string $name): string
{
    return strtoupper($name);
}

/**
 * @param list<string> $names
 *
 * @return array<string, array{first: string, lengths: non-empty-list<int>}>
 */
function isset_under_call_rows(array $names): array
{
    $rows = [];
    foreach ($names as $name) {
        if (isset($rows[isset_under_call_key($name)])) {
            $rows[isset_under_call_key($name)]['lengths'][] = strlen($name);
            continue;
        }

        $rows[isset_under_call_key($name)] = ['first' => $name, 'lengths' => [strlen($name)]];
    }

    return $rows;
}
