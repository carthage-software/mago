<?php

declare(strict_types=1);

final class OperandFailure extends Exception {}

/**
 * @throws OperandFailure
 */
function operand(): bool
{
    if (rand(0, 1)) {
        throw new OperandFailure();
    }

    return true;
}

function caught_right_of_and(bool $flag): bool
{
    try {
        return $flag && operand();
    } catch (OperandFailure) {
        return false;
    }
}

function caught_right_of_or(bool $flag): bool
{
    try {
        return $flag || operand();
    } catch (OperandFailure) {
        return false;
    }
}

function caught_in_an_elseif(bool $flag, bool $other): void
{
    try {
        if ($flag) {
            echo 'first';
        } elseif ($other && operand()) {
            echo 'second';
        }
    } catch (OperandFailure) {
        echo 'failed';
    }
}

function caught_in_a_while(bool $flag): void
{
    try {
        while ($flag && operand()) {
            echo 'again';
        }
    } catch (OperandFailure) {
        echo 'failed';
    }
}

function caught_in_a_for_step(int $count): void
{
    try {
        for (; $count < 3; operand()) {
            echo 'again';
        }
    } catch (OperandFailure) {
        echo 'failed';
    }
}

function never_thrown(): void
{
    try {
        echo 'nothing';
    // @mago-expect analysis:dead-catch
    } catch (OperandFailure) {
        echo 'failed';
    }
}
