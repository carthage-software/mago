<?php

declare(strict_types=1);

final class NullsafeOffsetKeyBox
{
    public function ok(int $index): bool
    {
        return $index >= 0;
    }
}

/**
 * @param array<int, NullsafeOffsetKeyBox|null> $boxes
 */
function nullsafe_call_writing_offset_key_does_not_narrow(array $boxes, int $index): void
{
    if ($boxes[$index]?->ok($index++)) {
        // @mago-expect analysis:possible-method-access-on-null
        $boxes[$index]->ok(1);
    }
}

/**
 * @param array<int, NullsafeOffsetKeyBox|null> $boxes
 */
function nullsafe_call_keeping_offset_key_narrows(array $boxes, int $index): void
{
    if ($boxes[$index]?->ok(1)) {
        $boxes[$index]->ok(1);
    }
}
