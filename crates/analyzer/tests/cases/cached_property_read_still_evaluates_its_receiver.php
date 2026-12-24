<?php

declare(strict_types=1);

final class CachedReceiverBox
{
    public null|int $value = null;
}

/**
 * @param list<CachedReceiverBox> $boxes
 *
 * @return 1
 */
function cached_property_read_with_side_effect(array $boxes): int
{
    $i = 0;
    echo $boxes[$i]->value;
    echo $boxes[$i++]->value;

    return $i;
}
