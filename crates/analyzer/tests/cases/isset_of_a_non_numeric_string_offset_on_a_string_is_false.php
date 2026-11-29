<?php

declare(strict_types=1);

/**
 * @return 'fallback'
 */
function string_offset_coalesce(string $value): string
{
    return $value['missing'] ?? 'fallback';
}
