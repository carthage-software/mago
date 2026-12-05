<?php

declare(strict_types=1);

/**
 * @template-covariant T
 *
 * @psalm-yield T
 */
interface Issue2944Request
{
}

/**
 * @template-covariant T
 *
 * @implements Issue2944Request<T>
 */
final readonly class Issue2944Load implements Issue2944Request
{
    public function __construct(
        public string $key,
    ) {}
}

final readonly class Issue2944User
{
    public function __construct(
        public int $id,
    ) {}
}

/**
 * @return Issue2944Load<Issue2944User>
 */
function issue2944LoadUser(int $id): Issue2944Load
{
    return new Issue2944Load((string) $id);
}

/**
 * @return Issue2944Load<int>
 */
function issue2944CountPosts(Issue2944User $user): Issue2944Load
{
    return new Issue2944Load((string) $user->id);
}

/**
 * @return Generator<int, Issue2944Load<mixed>, mixed, int>
 */
function issue2944PostCount(int $userId): Generator
{
    $user = yield issue2944LoadUser($userId);

    $count = yield issue2944CountPosts($user);

    return $count + 1;
}

/**
 * @return Generator<string, Issue2944Load<mixed>, mixed, int>
 */
function issue2944KeyedPostCount(int $userId): Generator
{
    $user = yield 'user' => issue2944LoadUser($userId);

    return $user->id;
}

/**
 * @return Generator<int, Issue2944Load<mixed>|string, string, string>
 */
function issue2944MixedYields(int $userId): Generator
{
    $value = yield 'plain';

    return $value . (yield issue2944LoadUser($userId))->id;
}
