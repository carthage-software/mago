<?php

declare(strict_types=1);

final class ElseifReassigningKeyBox
{
    public function count(): int
    {
        return 1;
    }
}

/**
 * @param array<int, ?ElseifReassigningKeyBox> $boxes
 */
function elseif_reassigning_key_forgets_item(array $boxes, int $index, int $other, bool $flag): void
{
    if ($boxes[$index] === null && $flag) {
        echo 1;
    } elseif (($index = $other) > 5 && $flag) {
        // @mago-expect analysis:possible-method-access-on-null
        $boxes[$index]->count();
    }
}
