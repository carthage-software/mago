<?php

declare(strict_types=1);

class Model {}

class Post extends Model {}

class Comment extends Model {}

/** @template T of Model */
class Box
{
    /** @param T $value */
    public function set(mixed $value): void
    {
        echo $value::class;
    }

    /** @param T $value */
    public function __construct(
        private mixed $value,
    ) {}

    /** @return T */
    public function get(): mixed
    {
        return $this->value;
    }
}

/**
 * @template T of Post
 *
 * @mixin Box<T>
 */
class Posts
{
    /** @param list<mixed> $arguments */
    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

/** @param Posts<*> $posts */
function read_star(Posts $posts): Post
{
    return $posts->get();
}

/** @param Posts<*> $posts */
function write_star(Posts $posts): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $posts->set(new Comment());
}

/** @param Posts<covariant Post> $posts */
function write_covariant(Posts $posts): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $posts->set(new Post());
}

/** @param Posts<Post> $posts */
function write_invariant(Posts $posts): void
{
    $posts->set(new Post());
}
