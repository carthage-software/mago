<?php

declare(strict_types=1);

/**
 * @param list<string> $paths
 *
 * @return array<int, non-empty-string>
 */
function existing_files(array $paths): array
{
    return array_filter($paths, 'is_file');
}
