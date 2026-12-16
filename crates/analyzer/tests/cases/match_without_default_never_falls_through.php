<?php

declare(strict_types=1);

enum MatchFallThroughResult
{
    case Success;
    case Failure;
}

function match_fall_through_exit(int $code): never
{
    exit($code);
}

/**
 * @throws \RuntimeException
 */
function match_fall_through_check(int $value): bool
{
    if ($value > 10) {
        throw new \RuntimeException('too large');
    }

    return $value > 5;
}

function match_fall_through_all_arms_exit(MatchFallThroughResult $result): never
{
    match ($result) {
        MatchFallThroughResult::Success => match_fall_through_exit(0),
        MatchFallThroughResult::Failure => match_fall_through_exit(1),
    };
}

function match_fall_through_all_arms_assign(MatchFallThroughResult $result): int
{
    match ($result) {
        MatchFallThroughResult::Success => $code = 0,
        MatchFallThroughResult::Failure => $code = 1,
    };

    return $code;
}

/**
 * @mago-expect analysis:missing-return-statement
 */
function match_fall_through_one_arm_continues(MatchFallThroughResult $result): never
{
    match ($result) {
        MatchFallThroughResult::Success => match_fall_through_exit(0),
        MatchFallThroughResult::Failure => print 'failed',
    };
}

/**
 * @throws \UnhandledMatchError
 */
function match_fall_through_not_exhaustive(int $value): never
{
    // @mago-expect analysis:match-not-exhaustive
    match ($value) {
        1 => match_fall_through_exit(0),
        2 => match_fall_through_exit(1),
    };
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function match_fall_through_unhandled_error(int $value): never
{
    // @mago-expect analysis:match-not-exhaustive
    match ($value) {
        1 => match_fall_through_exit(0),
        2 => match_fall_through_exit(1),
    };
}

/**
 * @throws \UnhandledMatchError
 *
 * @mago-expect analysis:unhandled-thrown-type
 */
function match_fall_through_throwing_condition(int $value): never
{
    // @mago-expect analysis:match-not-exhaustive
    match (true) {
        match_fall_through_check($value) => match_fall_through_exit(0),
    };
}
