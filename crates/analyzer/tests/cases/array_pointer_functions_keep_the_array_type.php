<?php

declare(strict_types=1);

/**
 * @param non-empty-list<string> $columns
 *
 * @return non-empty-list<string>
 */
function array_pointer_functions_keep_type(array $columns): array
{
    echo end($columns);
    echo reset($columns);
    echo next($columns);
    echo prev($columns);

    return $columns;
}
