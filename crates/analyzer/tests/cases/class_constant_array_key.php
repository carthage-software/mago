<?php

declare(strict_types=1);

final class ClassConstantArrayKey
{
    public const string KEY = 'samples';

    /**
     * @param array<string, string|list<string>|null> $row
     */
    public function self_key(array $row): string
    {
        if (!isset($row[self::KEY])) {
            return '';
        }

        if (is_array($row[self::KEY])) {
            return '';
        }

        return $row[self::KEY];
    }

    /**
     * @param array<string, string|list<string>|null> $row
     */
    public function mixed_spellings(array $row): string
    {
        if (!isset($row['samples']) || is_array($row[ClassConstantArrayKey::KEY])) {
            return '';
        }

        return $row[self::KEY];
    }
}
