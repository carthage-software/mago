<?php

declare(strict_types=1);

class SavedConditionBase
{
}

final class SavedConditionWinner extends SavedConditionBase
{
    public function win(): int
    {
        return 2;
    }
}

/**
 * @param list<bool> $flags
 */
function saved_condition_foreach(SavedConditionBase $value, array $flags): int
{
    $ok = $value instanceof SavedConditionWinner;
    foreach ($flags as $ok) {
        echo $ok ? 'y' : 'n';
    }

    if ($ok && $value instanceof SavedConditionWinner) {
        return $value->win();
    }

    return 0;
}

/**
 * @throws RuntimeException
 */
function saved_condition_may_throw(): void
{
    throw new RuntimeException('failed');
}

function saved_condition_catch(?string $name): int
{
    $ok = is_string($name);
    try {
        saved_condition_may_throw();
    } catch (RuntimeException) {
        $name = null;
    }

    if ($ok && is_string($name)) {
        return strlen($name);
    }

    return 0;
}
