<?php

declare(strict_types=1);

final class OrWithLiteralFalse
{
    public function ok(): bool
    {
        return true;
    }
}

function or_with_literal_false_narrows_like_its_other_operand(?OrWithLiteralFalse $value): bool
{
    // @mago-expect analysis:redundant-logical-operation
    return ($value !== null || false) && $value->ok();
}

function short_ternary_with_literal_false_narrows_like_its_condition(?OrWithLiteralFalse $value): bool
{
    return ($value !== null ?: false) && $value->ok();
}
