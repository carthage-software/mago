<?php

namespace Uri {
    use Mago;

    #[Mago\AvailableSince(80500)]
    class UriException extends \Exception {}

    #[Mago\AvailableSince(80500)]
    class UriError extends \Error {}

    #[Mago\AvailableSince(80500)]
    class InvalidUriException extends UriException {}

    #[Mago\AvailableSince(80500)]
    enum UriComparisonMode
    {
        case IncludeFragment;
        case ExcludeFragment;
    }
}

namespace Uri\Rfc3986 {
    use Mago;

    #[Mago\AvailableSince(80600)]
    enum UriType
    {
        case AbsolutePathReference;
        case RelativePathReference;
        case NetworkPathReference;
        case Uri;
    }

    #[Mago\AvailableSince(80600)]
    enum UriHostType
    {
        case IpV4;
        case IpV6;
        case IpVFuture;
        case RegisteredName;
    }

    #[Mago\AvailableSince(80600)]
    final class UriBuilder
    {
        public function reset(): static {}

        public function setScheme(?string $scheme): static {}

        public function setUserInfo(#[\SensitiveParameter] ?string $userInfo): static {}

        public function setHost(?string $host): static {}

        public function setPort(?int $port): static {}

        public function setPath(string $path): static {}

        public function setQuery(?string $query): static {}

        public function setFragment(?string $fragment): static {}

        public function build(?Uri $baseUrl = null): Uri {}
    }

    #[Mago\AvailableSince(80500)]
    final readonly class Uri
    {
        public static function parse(string $uri, ?Uri $baseUrl = null): ?static {}

        public function __construct(string $uri, ?Uri $baseUrl = null) {}

        #[Mago\AvailableSince(80600)]
        public function getUriType(): ?UriType {}

        public function getScheme(): ?string {}

        public function getRawScheme(): ?string {}

        public function withScheme(?string $scheme): static {}

        public function getUserInfo(): ?string {}

        public function getRawUserInfo(): ?string {}

        public function withUserInfo(?string $userinfo): static {}

        public function getUsername(): ?string {}

        public function getRawUsername(): ?string {}

        public function getPassword(): ?string {}

        public function getRawPassword(): ?string {}

        public function getHost(): ?string {}

        public function getRawHost(): ?string {}

        #[Mago\AvailableSince(80600)]
        public function getHostType(): ?UriHostType {}

        public function withHost(?string $host): static {}

        public function getPort(): ?int {}

        public function withPort(?int $port): static {}

        public function getPath(): string {}

        public function getRawPath(): string {}

        public function withPath(string $path): static {}

        public function getQuery(): ?string {}

        public function getRawQuery(): ?string {}

        public function withQuery(?string $query): static {}

        public function getFragment(): ?string {}

        public function getRawFragment(): ?string {}

        public function withFragment(?string $fragment): static {}

        public function equals(
            Uri $uri,
            \Uri\UriComparisonMode $comparisonMode = \Uri\UriComparisonMode::ExcludeFragment,
        ): bool {}

        public function toString(): string {}

        public function toRawString(): string {}

        public function resolve(string $uri): static {}

        public function __serialize(): array {}

        public function __unserialize(array $data): void {}

        public function __debugInfo(): array {}
    }
}

namespace Uri\WhatWg {
    use Mago;

    #[Mago\AvailableSince(80500)]
    class InvalidUrlException extends \Uri\InvalidUriException
    {
        public readonly array $errors;

        public function __construct(
            string $message = '',
            array $errors = [],
            int $code = 0,
            ?\Throwable $previous = null,
        ) {}
    }

    #[Mago\AvailableSince(80500)]
    enum UrlValidationErrorType
    {
        case DomainToAscii;
        case DomainToUnicode;
        case DomainInvalidCodePoint;
        case HostInvalidCodePoint;
        case Ipv4EmptyPart;
        case Ipv4TooManyParts;
        case Ipv4NonNumericPart;
        case Ipv4NonDecimalPart;
        case Ipv4OutOfRangePart;
        case Ipv6Unclosed;
        case Ipv6InvalidCompression;
        case Ipv6TooManyPieces;
        case Ipv6MultipleCompression;
        case Ipv6InvalidCodePoint;
        case Ipv6TooFewPieces;
        case Ipv4InIpv6TooManyPieces;
        case Ipv4InIpv6InvalidCodePoint;
        case Ipv4InIpv6OutOfRangePart;
        case Ipv4InIpv6TooFewParts;
        case InvalidUrlUnit;
        case SpecialSchemeMissingFollowingSolidus;
        case MissingSchemeNonRelativeUrl;
        case InvalidReverseSoldius;
        case InvalidCredentials;
        case HostMissing;
        case PortOutOfRange;
        case PortInvalid;
        case FileInvalidWindowsDriveLetter;
        case FileInvalidWindowsDriveLetterHost;
    }

    #[Mago\AvailableSince(80500)]
    final readonly class UrlValidationError
    {
        public readonly string $context;
        public readonly UrlValidationErrorType $type;
        public readonly bool $failure;

        public function __construct(string $context, UrlValidationErrorType $type, bool $failure) {}
    }

    #[Mago\AvailableSince(80600)]
    enum UrlHostType
    {
        case IpV4;
        case IpV6;
        case Domain;
        case Opaque;
        case Empty;
    }

    #[Mago\AvailableSince(80600)]
    final class UrlBuilder
    {
        public function reset(): static {}

        public function setScheme(string $scheme): static {}

        public function setUsername(?string $username): static {}

        public function setPassword(#[\SensitiveParameter] ?string $password): static {}

        public function setHost(?string $host): static {}

        public function setPort(?int $port): static {}

        public function setPath(string $path): static {}

        public function setQuery(?string $query): static {}

        public function setFragment(?string $fragment): static {}

        /**
         * @param-out array<int, UrlValidationError> $softErrors
         */
        public function build(?Url $baseUrl = null, &$softErrors = null): Url {}
    }

    #[Mago\AvailableSince(80500)]
    final readonly class Url
    {
        /**
         * @param-out array<int, UrlValidationError> $errors
         */
        public static function parse(string $uri, ?Url $baseUrl = null, &$errors = null): ?static {}

        /**
         * @param-out array<int, UrlValidationError> $softErrors
         */
        public function __construct(string $uri, ?Url $baseUrl = null, &$softErrors = null) {}

        public function getScheme(): string {}

        public function withScheme(string $scheme): static {}

        #[Mago\AvailableSince(80600)]
        public function isSpecialScheme(): bool {}

        public function getUsername(): ?string {}

        public function withUsername(?string $username): static {}

        public function getPassword(): ?string {}

        public function withPassword(?string $password): static {}

        public function getAsciiHost(): ?string {}

        public function getUnicodeHost(): ?string {}

        #[Mago\AvailableSince(80600)]
        public function getHostType(): ?UrlHostType {}

        public function withHost(?string $host): static {}

        public function getPort(): ?int {}

        public function withPort(?int $port): static {}

        public function getPath(): string {}

        public function withPath(string $path): static {}

        public function getQuery(): ?string {}

        public function withQuery(?string $query): static {}

        public function getFragment(): ?string {}

        public function withFragment(?string $fragment): static {}

        public function equals(
            Url $url,
            \Uri\UriComparisonMode $comparisonMode = \Uri\UriComparisonMode::ExcludeFragment,
        ): bool {}

        public function toAsciiString(): string {}

        public function toUnicodeString(): string {}

        /**
         * @param-out array<int, UrlValidationError> $softErrors
         */
        public function resolve(string $uri, &$softErrors = null): static {}

        public function __serialize(): array {}

        public function __unserialize(array $data): void {}

        public function __debugInfo(): array {}
    }

    #[Mago\AvailableSince(80600)]
    enum UrlPercentEncodingMode
    {
        case Username;
        case Password;
        case OpaqueHost;
        case Path;
        case OpaquePath;
        case PathSegment;
        case Query;
        case SpecialQuery;
        case FormQuery;
        case Fragment;
    }

    #[Mago\AvailableSince(80600)]
    function url_percent_encode(string $input, UrlPercentEncodingMode $mode): string {}
}
