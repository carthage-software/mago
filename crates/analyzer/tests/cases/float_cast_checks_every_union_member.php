<?php

declare(strict_types=1);

final class ObjectCastFailure {}

function float_cast_every_member(
    false|ObjectCastFailure $value,
    int|ObjectCastFailure $with_int,
): void {
    // @mago-expect analysis:invalid-type-cast
    echo (float) $value;
    // @mago-expect analysis:invalid-type-cast
    echo (float) $with_int;
}
