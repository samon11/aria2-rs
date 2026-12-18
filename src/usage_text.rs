//! Ported from aria2 src/usage_text.h.
//!
//! All `TEXT_*` constants from the C++ header are reproduced as `pub const &str`
//! values with identical names and text content. These are used by the CLI help
//! system to display option descriptions.

/// C++ `TEXT_DIR`
pub const TEXT_DIR: &str = " -d, --dir=DIR                The directory to store the downloaded file.";

/// C++ `TEXT_OUT`
pub const TEXT_OUT: &str = " -o, --out=FILE               The file name of the downloaded file. It is\n                              always relative to the directory given in -d\n                              option. When the -Z option is used, this option\n                              will be ignored.";

/// C++ `TEXT_LOG`
pub const TEXT_LOG: &str = " -l, --log=LOG                The file name of the log file. If '-' is\n                              specified, log is written to stdout.";

/// C++ `TEXT_DAEMON`
pub const TEXT_DAEMON: &str = " -D, --daemon[=true|false]    Run as daemon. The current working directory will\n                              be changed to \"/\" and standard input, standard\n                              output and standard error will be redirected to\n                              \"/dev/null\".";

/// C++ `TEXT_SPLIT`
pub const TEXT_SPLIT: &str = " -s, --split=N                Download a file using N connections. If more\n                              than N URIs are given, first N URIs are used and\n                              remaining URLs are used for backup. If less than\n                              N URIs are given, those URLs are used more than\n                              once so that N connections total are made\n                              simultaneously. The number of connections to the\n                              same host is restricted by the \n                              --max-connection-per-server option. See also the\n                              --min-split-size option.";

/// C++ `TEXT_RETRY_WAIT`
pub const TEXT_RETRY_WAIT: &str = " --retry-wait=SEC             Set the seconds to wait between retries. \n                              With SEC > 0, aria2 will retry download when the\n                              HTTP server returns 503 response.";

/// C++ `TEXT_TIMEOUT`
pub const TEXT_TIMEOUT: &str = " -t, --timeout=SEC            Set timeout in seconds.";

/// C++ `TEXT_MAX_TRIES`
pub const TEXT_MAX_TRIES: &str = " -m, --max-tries=N            Set number of tries. 0 means unlimited.";

/// C++ `TEXT_HTTP_PROXY`
pub const TEXT_HTTP_PROXY: &str = " --http-proxy=PROXY           Use a proxy server for HTTP. To override a\n                              previously defined proxy, use \"\".\n                              See also the --all-proxy option.\n                              This affects all http downloads.";

/// C++ `TEXT_HTTPS_PROXY`
pub const TEXT_HTTPS_PROXY: &str = " --https-proxy=PROXY          Use a proxy server for HTTPS. To override a \n                              previously defined proxy, use \"\".\n                              See also the --all-proxy option.\n                              This affects all https downloads.";

/// C++ `TEXT_FTP_PROXY`
pub const TEXT_FTP_PROXY: &str = " --ftp-proxy=PROXY            Use a proxy server for FTP. To override a \n                              previously defined proxy, use \"\".\n                              See also the --all-proxy option.\n                              This affects all ftp downloads.";

/// C++ `TEXT_ALL_PROXY`
pub const TEXT_ALL_PROXY: &str = " --all-proxy=PROXY            Use a proxy server for all protocols. To override\n                              a previously defined proxy, use \"\".\n                              You also can override this setting and specify a\n                              proxy server for a particular protocol using the\n                              --http-proxy, --https-proxy and --ftp-proxy\n                              options.\n                              This affects all downloads.";

/// C++ `TEXT_HTTP_USER`
pub const TEXT_HTTP_USER: &str = " --http-user=USER             Set HTTP user. This affects all URLs.";

/// C++ `TEXT_HTTP_PASSWD`
pub const TEXT_HTTP_PASSWD: &str = " --http-passwd=PASSWD         Set HTTP password. This affects all URLs.";

/// C++ `TEXT_PROXY_METHOD`
pub const TEXT_PROXY_METHOD: &str = " --proxy-method=METHOD        Set the method to use in proxy request.";

/// C++ `TEXT_REFERER`
pub const TEXT_REFERER: &str = " --referer=REFERER            Set an http referrer (Referer). This affects\n                              all http/https downloads. If \"*\" is given,\n                              the download URI is also used as the referrer.\n                              This may be useful when used together with\n                              the -P option.";

/// C++ `TEXT_FTP_USER`
pub const TEXT_FTP_USER: &str = " --ftp-user=USER              Set FTP user. This affects all URLs.";

/// C++ `TEXT_FTP_PASSWD`
pub const TEXT_FTP_PASSWD: &str = " --ftp-passwd=PASSWD          Set FTP password. This affects all URLs.";

/// C++ `TEXT_FTP_TYPE`
pub const TEXT_FTP_TYPE: &str = " --ftp-type=TYPE              Set FTP transfer type.";

/// C++ `TEXT_FTP_PASV`
pub const TEXT_FTP_PASV: &str = " -p, --ftp-pasv[=true|false]  Use the passive mode in FTP. If false is given,\n                              the active mode will be used.";

/// C++ `TEXT_LOWEST_SPEED_LIMIT`
pub const TEXT_LOWEST_SPEED_LIMIT: &str = " --lowest-speed-limit=SPEED   Close connection if download speed is lower than\n                              or equal to this value(bytes per sec).\n                              0 means aria2 does not have a lowest speed limit.\n                              You can append K or M(1K = 1024, 1M = 1024K).\n                              This option does not affect BitTorrent downloads.";

/// C++ `TEXT_MAX_OVERALL_DOWNLOAD_LIMIT`
pub const TEXT_MAX_OVERALL_DOWNLOAD_LIMIT: &str = " --max-overall-download-limit=SPEED Set max overall download speed in bytes/sec.\n                              0 means unrestricted.\n                              You can append K or M(1K = 1024, 1M = 1024K).\n                              To limit the download speed per download, use\n                              --max-download-limit option.";

/// C++ `TEXT_MAX_DOWNLOAD_LIMIT`
pub const TEXT_MAX_DOWNLOAD_LIMIT: &str = " --max-download-limit=SPEED   Set max download speed per each download in\n                              bytes/sec. 0 means unrestricted.\n                              You can append K or M(1K = 1024, 1M = 1024K).\n                              To limit the overall download speed, use\n                              --max-overall-download-limit option.";

/// C++ `TEXT_FILE_ALLOCATION`
pub const TEXT_FILE_ALLOCATION: &str = " --file-allocation=METHOD     Specify file allocation method.\n                              'none' doesn't pre-allocate file space. 'prealloc'\n                              pre-allocates file space before download begins.\n                              This may take some time depending on the size of\n                              the file.\n                              If you are using newer file systems such as ext4\n                              (with extents support), btrfs, xfs or NTFS\n                              (MinGW build only), 'falloc' is your best\n                              choice. It allocates large(few GiB) files\n                              almost instantly. Don't use 'falloc' with legacy\n                              file systems such as ext3 and FAT32 because it\n                              takes almost the same time as 'prealloc' and it\n                              blocks aria2 entirely until allocation finishes.\n                              'falloc' may not be available if your system\n                              doesn't have posix_fallocate() function.\n                              'trunc' uses ftruncate() system call or\n                              platform-specific counterpart to truncate a file\n                              to a specified length.";

/// C++ `TEXT_NO_FILE_ALLOCATION_LIMIT`
pub const TEXT_NO_FILE_ALLOCATION_LIMIT: &str = " --no-file-allocation-limit=SIZE No file allocation is made for files whose\n                              size is smaller than SIZE.\n                              You can append K or M(1K = 1024, 1M = 1024K).";

/// C++ `TEXT_ENABLE_DIRECT_IO`
pub const TEXT_ENABLE_DIRECT_IO: &str = " --enable-direct-io[=true|false] Enable directI/O, which lowers cpu usage while\n                              allocating files.\n                              Turn off if you encounter any error";

/// C++ `TEXT_ALLOW_OVERWRITE`
pub const TEXT_ALLOW_OVERWRITE: &str = " --allow-overwrite[=true|false] Restart download from scratch if the\n                              corresponding control file doesn't exist.  See\n                              also --auto-file-renaming option.";

/// C++ `TEXT_ALLOW_PIECE_LENGTH_CHANGE`
pub const TEXT_ALLOW_PIECE_LENGTH_CHANGE: &str = " --allow-piece-length-change[=true|false] If false is given, aria2 aborts\n                              download when a piece length is different from\n                              one in a control file. If true is given, you can\n                              proceed but some download progress will be lost.";

/// C++ `TEXT_FORCE_SEQUENTIAL`
pub const TEXT_FORCE_SEQUENTIAL: &str = " -Z, --force-sequential[=true|false] Fetch URIs in the command-line sequentially\n                              and download each URI in a separate session, like\n                              the usual command-line download utilities.";

/// C++ `TEXT_AUTO_FILE_RENAMING`
pub const TEXT_AUTO_FILE_RENAMING: &str = " --auto-file-renaming[=true|false] Rename file name if the same file already\n                              exists. This option works only in http(s)/ftp\n                              download.\n                              The new file name has a dot and a number(1..9999)\n                              appended after the name, but before the file\n                              extension, if any.";

/// C++ `TEXT_PARAMETERIZED_URI`
pub const TEXT_PARAMETERIZED_URI: &str = " -P, --parameterized-uri[=true|false] Enable parameterized URI support.\n                              You can specify set of parts:\n                              http://{sv1,sv2,sv3}/foo.iso\n                              Also you can specify numeric sequences with step\n                              counter:\n                              http://host/image[000-100:2].img\n                              A step counter can be omitted.\n                              If all URIs do not point to the same file, such\n                              as the second example above, -Z option is\n                              required.";

/// C++ `TEXT_ENABLE_HTTP_KEEP_ALIVE`
pub const TEXT_ENABLE_HTTP_KEEP_ALIVE: &str = " --enable-http-keep-alive[=true|false] Enable HTTP/1.1 persistent connection.";

/// C++ `TEXT_ENABLE_HTTP_PIPELINING`
pub const TEXT_ENABLE_HTTP_PIPELINING: &str = " --enable-http-pipelining[=true|false] Enable HTTP/1.1 pipelining.";

/// C++ `TEXT_CHECK_INTEGRITY`
pub const TEXT_CHECK_INTEGRITY: &str = " -V, --check-integrity[=true|false] Check file integrity by validating piece\n                              hashes or a hash of entire file. This option has\n                              effect only in BitTorrent, Metalink downloads\n                              with checksums or HTTP(S)/FTP downloads with\n                              --checksum option. If piece hashes are provided,\n                              this option can detect damaged portions of a file\n                              and re-download them. If a hash of entire file is\n                              provided, hash check is only done when file has\n                              been already download. This is determined by file\n                              length. If hash check fails, file is\n                              re-downloaded from scratch. If both piece hashes\n                              and a hash of entire file are provided, only\n                              piece hashes are used.";

/// C++ `TEXT_BT_HASH_CHECK_SEED`
pub const TEXT_BT_HASH_CHECK_SEED: &str = " --bt-hash-check-seed[=true|false] If true is given, after hash check using\n                              --check-integrity option and file is complete,\n                              continue to seed file. If you want to check file\n                              and download it only when it is damaged or\n                              incomplete, set this option to false.\n                              This option has effect only on BitTorrent\n                              download.";

/// C++ `TEXT_REALTIME_CHUNK_CHECKSUM`
pub const TEXT_REALTIME_CHUNK_CHECKSUM: &str = " --realtime-chunk-checksum[=true|false]  Validate chunk of data by calculating\n                              checksum while downloading a file if chunk\n                              checksums are provided.";

/// C++ `TEXT_CONTINUE`
pub const TEXT_CONTINUE: &str = " -c, --continue[=true|false]  Continue downloading a partially downloaded\n                              file. Use this option to resume a download\n                              started by a web browser or another program\n                              which downloads files sequentially from the\n                              beginning. Currently this option is only\n                              applicable to http(s)/ftp downloads.";

/// C++ `TEXT_USER_AGENT`
pub const TEXT_USER_AGENT: &str = " -U, --user-agent=USER_AGENT  Set user agent for http(s) downloads.";

/// C++ `TEXT_NO_NETRC`
pub const TEXT_NO_NETRC: &str = " -n, --no-netrc[=true|false]  Disables netrc support.";

/// C++ `TEXT_NETRC_PATH`
pub const TEXT_NETRC_PATH: &str = " --netrc-path=FILE            Specify the path to the netrc file.";

/// C++ `TEXT_INPUT_FILE`
pub const TEXT_INPUT_FILE: &str = " -i, --input-file=FILE        Downloads URIs found in FILE. You can specify\n                              multiple URIs for a single entity: separate\n                              URIs on a single line using the TAB character.\n                              Reads input from stdin when '-' is specified.\n                              Additionally, options can be specified after each\n                              line of URI. This optional line must start with\n                              one or more white spaces and have one option per\n                              single line. See INPUT FILE section of man page\n                              for details. See also --deferred-input option.";

/// C++ `TEXT_MAX_CONCURRENT_DOWNLOADS`
pub const TEXT_MAX_CONCURRENT_DOWNLOADS: &str = " -j, --max-concurrent-downloads=N Set maximum number of parallel downloads for\n                              every static (HTTP/FTP) URL, torrent and metalink.\n                              See also --split and --optimize-concurrent-downloads options.";

/// C++ `TEXT_OPTIMIZE_CONCURRENT_DOWNLOADS`
pub const TEXT_OPTIMIZE_CONCURRENT_DOWNLOADS: &str = " --optimize-concurrent-downloads[=true|false|A:B] Optimizes the number of\n                              concurrent downloads according to the bandwidth\n                              available. aria2 uses the download speed observed\n                              in the previous downloads to adapt the number of\n                              downloads launched in parallel according to the\n                              rule N = A + B Log10(speed in Mbps). The\n                              coefficients A and B can be customized in the\n                              option arguments with A and B separated by a\n                              colon. The default values (A=5,B=25) lead to\n                              using typically 5 parallel downloads on 1Mbps\n                              networks and above 50 on 100Mbps networks. The\n                              number of parallel downloads remains constrained\n                              under the maximum defined by the\n                              max-concurrent-downloads parameter.";

/// C++ `TEXT_LOAD_COOKIES`
pub const TEXT_LOAD_COOKIES: &str = " --load-cookies=FILE          Load Cookies from FILE using the Firefox3 format\n                              and Mozilla/Firefox(1.x/2.x)/Netscape format.";

/// C++ `TEXT_SAVE_COOKIES`
pub const TEXT_SAVE_COOKIES: &str = " --save-cookies=FILE          Save Cookies to FILE in Mozilla/Firefox(1.x/2.x)/\n                              Netscape format. If FILE already exists, it is\n                              overwritten. Session Cookies are also saved and\n                              their expiry values are treated as 0.";

/// C++ `TEXT_SHOW_FILES`
pub const TEXT_SHOW_FILES: &str = " -S, --show-files[=true|false] Print file listing of .torrent, .meta4 and\n                              .metalink file and exit. More detailed\n                              information will be listed in case of torrent\n                              file.";

/// C++ `TEXT_SELECT_FILE`
pub const TEXT_SELECT_FILE: &str = " --select-file=INDEX...       Set file to download by specifying its index.\n                              You can find the file index using the\n                              --show-files option. Multiple indexes can be\n                              specified by using ',', for example: \"3,6\".\n                              You can also use '-' to specify a range: \"1-5\".\n                              ',' and '-' can be used together.\n                              When used with the -M option, index may vary\n                              depending on the query(see --metalink-* options).";

/// C++ `TEXT_TORRENT_FILE`
pub const TEXT_TORRENT_FILE: &str = " -T, --torrent-file=TORRENT_FILE  The path to the .torrent file.";

/// C++ `TEXT_FOLLOW_TORRENT`
pub const TEXT_FOLLOW_TORRENT: &str = " --follow-torrent=true|false|mem If true or mem is specified, when a file\n                              whose suffix is .torrent or content type is\n                              application/x-bittorrent is downloaded, aria2\n                              parses it as a torrent file and downloads files\n                              mentioned in it.\n                              If mem is specified, a torrent file is not\n                              written to the disk, but is just kept in memory.\n                              If false is specified, the .torrent file is\n                              downloaded to the disk, but is not parsed as a\n                              torrent and its contents are not downloaded.";

/// C++ `TEXT_LISTEN_PORT`
pub const TEXT_LISTEN_PORT: &str = " --listen-port=PORT...        Set TCP port number for BitTorrent downloads.\n                              Multiple ports can be specified by using ',',\n                              for example: \"6881,6885\". You can also use '-'\n                              to specify a range: \"6881-6999\". ',' and '-' can\n                              be used together.";

/// C++ `TEXT_MAX_OVERALL_UPLOAD_LIMIT`
pub const TEXT_MAX_OVERALL_UPLOAD_LIMIT: &str = " --max-overall-upload-limit=SPEED Set max overall upload speed in bytes/sec.\n                              0 means unrestricted.\n                              You can append K or M(1K = 1024, 1M = 1024K).\n                              To limit the upload speed per torrent, use\n                              --max-upload-limit option.";

/// C++ `TEXT_MAX_UPLOAD_LIMIT`
pub const TEXT_MAX_UPLOAD_LIMIT: &str = " -u, --max-upload-limit=SPEED Set max upload speed per each torrent in\n                              bytes/sec. 0 means unrestricted.\n                              You can append K or M(1K = 1024, 1M = 1024K).\n                              To limit the overall upload speed, use\n                              --max-overall-upload-limit option.";

/// C++ `TEXT_SEED_TIME`
pub const TEXT_SEED_TIME: &str = " --seed-time=MINUTES          Specify seeding time in (fractional) minutes.\n                              Also see the --seed-ratio option.";

/// C++ `TEXT_SEED_RATIO`
pub const TEXT_SEED_RATIO: &str = " --seed-ratio=RATIO           Specify share ratio. Seed completed torrents\n                              until share ratio reaches RATIO.\n                              You are strongly encouraged to specify equals or\n                              more than 1.0 here. Specify 0.0 if you intend to\n                              do seeding regardless of share ratio.\n                              If --seed-time option is specified along with\n                              this option, seeding ends when at least one of\n                              the conditions is satisfied.";

/// C++ `TEXT_PEER_ID_PREFIX`
pub const TEXT_PEER_ID_PREFIX: &str = " --peer-id-prefix=PEER_ID_PREFIX Specify the prefix of peer ID. The peer ID in\n                              BitTorrent is 20 byte length. If more than 20\n                              bytes are specified, only first 20 bytes are\n                              used. If less than 20 bytes are specified, random\n                              byte data are added to make its length 20 bytes.";

/// C++ `TEXT_PEER_AGENT`
pub const TEXT_PEER_AGENT: &str = " --peer-agent=PEER_AGENT  Set client reported during Extended torrent handshakes";

/// C++ `TEXT_ENABLE_PEER_EXCHANGE`
pub const TEXT_ENABLE_PEER_EXCHANGE: &str = " --enable-peer-exchange[=true|false] Enable Peer Exchange extension.";

/// C++ `TEXT_ENABLE_DHT`
pub const TEXT_ENABLE_DHT: &str = " --enable-dht[=true|false]    Enable IPv4 DHT functionality. It also enables\n                              UDP tracker support. If a private flag is set\n                              in a torrent, aria2 doesn't use DHT for that\n                              download even if ``true`` is given.";

/// C++ `TEXT_DHT_LISTEN_PORT`
pub const TEXT_DHT_LISTEN_PORT: &str = " --dht-listen-port=PORT...    Set UDP listening port used by DHT(IPv4, IPv6)\n                              and UDP tracker. Multiple ports can be specified\n                              by using ',', for example: \"6881,6885\". You can\n                              also use '-' to specify a range: \"6881-6999\".\n                              ',' and '-' can be used together.";

/// C++ `TEXT_DHT_ENTRY_POINT`
pub const TEXT_DHT_ENTRY_POINT: &str = " --dht-entry-point=HOST:PORT  Set host and port as an entry point to IPv4 DHT\n                              network.";

/// C++ `TEXT_DHT_FILE_PATH`
pub const TEXT_DHT_FILE_PATH: &str = " --dht-file-path=PATH         Change the IPv4 DHT routing table file to PATH.";

/// C++ `TEXT_BT_MIN_CRYPTO_LEVEL`
pub const TEXT_BT_MIN_CRYPTO_LEVEL: &str = " --bt-min-crypto-level=plain|arc4 Set minimum level of encryption method.\n                              If several encryption methods are provided by a\n                              peer, aria2 chooses the lowest one which satisfies\n                              the given level.";

/// C++ `TEXT_BT_REQUIRE_CRYPTO`
pub const TEXT_BT_REQUIRE_CRYPTO: &str = " --bt-require-crypto[=true|false] If true is given, aria2 doesn't accept and\n                              establish connection with legacy BitTorrent\n                              handshake. Thus aria2 always uses Obfuscation\n                              handshake.";

/// C++ `TEXT_BT_REQUEST_PEER_SPEED_LIMIT`
pub const TEXT_BT_REQUEST_PEER_SPEED_LIMIT: &str = " --bt-request-peer-speed-limit=SPEED If the whole download speed of every\n                              torrent is lower than SPEED, aria2 temporarily\n                              increases the number of peers to try for more\n                              download speed. Configuring this option with your\n                              preferred download speed can increase your\n                              download speed in some cases.\n                              You can append K or M(1K = 1024, 1M = 1024K).";

/// C++ `TEXT_BT_MAX_OPEN_FILES`
pub const TEXT_BT_MAX_OPEN_FILES: &str = " --bt-max-open-files=NUM      Specify maximum number of files to open in\n                              multi-file BitTorrent/Metalink downloads\n                              globally.";

/// C++ `TEXT_BT_SEED_UNVERIFIED`
pub const TEXT_BT_SEED_UNVERIFIED: &str = " --bt-seed-unverified[=true|false] Seed previously downloaded files without\n                              verifying piece hashes.";

/// C++ `TEXT_BT_MAX_PEERS`
pub const TEXT_BT_MAX_PEERS: &str = " --bt-max-peers=NUM           Specify the maximum number of peers per torrent.\n                              0 means unlimited.\n                              See also --bt-request-peer-speed-limit option.";

/// C++ `TEXT_METALINK_FILE`
pub const TEXT_METALINK_FILE: &str = " -M, --metalink-file=METALINK_FILE The file path to the .meta4 and .metalink\n                              file. Reads input from stdin when '-' is\n                              specified.";

/// C++ `TEXT_METALINK_SERVERS`
pub const TEXT_METALINK_SERVERS: &str = " -C, --metalink-servers=NUM_SERVERS The number of servers to connect to\n                              simultaneously. Some Metalinks regulate the\n                              number of servers to connect. aria2 strictly\n                              respects them. This means that if Metalink defines\n                              the maxconnections attribute lower than\n                              NUM_SERVERS, then aria2 uses the value of\n                              maxconnections attribute instead of NUM_SERVERS.\n                              See also -s and -j options.";

/// C++ `TEXT_METALINK_VERSION`
pub const TEXT_METALINK_VERSION: &str = " --metalink-version=VERSION   The version of the file to download.";

/// C++ `TEXT_METALINK_LANGUAGE`
pub const TEXT_METALINK_LANGUAGE: &str = " --metalink-language=LANGUAGE The language of the file to download.";

/// C++ `TEXT_METALINK_OS`
pub const TEXT_METALINK_OS: &str = " --metalink-os=OS             The operating system of the file to download.";

/// C++ `TEXT_METALINK_LOCATION`
pub const TEXT_METALINK_LOCATION: &str = " --metalink-location=LOCATION[,...] The location of the preferred server.\n                              A comma-delimited list of locations is\n                              acceptable.";

/// C++ `TEXT_METALINK_PREFERRED_PROTOCOL`
pub const TEXT_METALINK_PREFERRED_PROTOCOL: &str = " --metalink-preferred-protocol=PROTO Specify preferred protocol. Specify 'none'\n                              if you don't have any preferred protocol.";

/// C++ `TEXT_FOLLOW_METALINK`
pub const TEXT_FOLLOW_METALINK: &str = " --follow-metalink=true|false|mem If true or mem is specified, when a file\n                              whose suffix is .meta4 or .metalink, or content\n                              type of application/metalink4+xml or\n                              application/metalink+xml is downloaded, aria2\n                              parses it as a metalink file and downloads files\n                              mentioned in it.\n                              If mem is specified, a metalink file is not\n                              written to the disk, but is just kept in memory.\n                              If false is specified, the .metalink file is\n                              downloaded to the disk, but is not parsed as a\n                              metalink file and its contents are not\n                              downloaded.";

/// C++ `TEXT_METALINK_ENABLE_UNIQUE_PROTOCOL`
pub const TEXT_METALINK_ENABLE_UNIQUE_PROTOCOL: &str = " --metalink-enable-unique-protocol[=true|false] If true is given and several\n                              protocols are available for a mirror in a metalink\n                              file, aria2 uses one of them.\n                              Use --metalink-preferred-protocol option to\n                              specify the preference of protocol.";

/// C++ `TEXT_VERSION`
pub const TEXT_VERSION: &str = " -v, --version                Print the version number and exit.";

/// C++ `TEXT_HELP`
pub const TEXT_HELP: &str = " -h, --help[=TAG|KEYWORD]     Print usage and exit.\n                              The help messages are classified with tags. A tag\n                              starts with \"#\". For example, type \"--help=#http\"\n                              to get the usage for the options tagged with\n                              \"#http\". If non-tag word is given, print the usage\n                              for the options whose name includes that word.";

/// C++ `TEXT_NO_CONF`
pub const TEXT_NO_CONF: &str = " --no-conf[=true|false]       Disable loading aria2.conf file.";

/// C++ `TEXT_CONF_PATH`
pub const TEXT_CONF_PATH: &str = " --conf-path=PATH             Change the configuration file path to PATH.";

/// C++ `TEXT_STOP`
pub const TEXT_STOP: &str = " --stop=SEC                   Stop application after SEC seconds has passed.\n                              If 0 is given, this feature is disabled.";

/// C++ `TEXT_HEADER`
pub const TEXT_HEADER: &str = " --header=HEADER              Append HEADER to HTTP request header. You can use\n                              this option repeatedly to specify more than one\n                              header:\n                              aria2c --header=\"X-A: b78\" --header=\"X-B: 9J1\"\n                              http://host/file";

/// C++ `TEXT_QUIET`
pub const TEXT_QUIET: &str = " -q, --quiet[=true|false]     Make aria2 quiet(no console output).";

/// C++ `TEXT_ASYNC_DNS`
pub const TEXT_ASYNC_DNS: &str = " --async-dns[=true|false]     Enable asynchronous DNS.";

/// C++ `TEXT_FTP_REUSE_CONNECTION`
pub const TEXT_FTP_REUSE_CONNECTION: &str = " --ftp-reuse-connection[=true|false] Reuse connection in FTP.";

/// C++ `TEXT_SUMMARY_INTERVAL`
pub const TEXT_SUMMARY_INTERVAL: &str = " --summary-interval=SEC       Set interval to output download progress summary.\n                              Setting 0 suppresses the output.";

/// C++ `TEXT_LOG_LEVEL`
pub const TEXT_LOG_LEVEL: &str = " --log-level=LEVEL            Set log level to output to file specified using\n                             --log option.";

/// C++ `TEXT_REMOTE_TIME`
pub const TEXT_REMOTE_TIME: &str = " -R, --remote-time[=true|false] Retrieve timestamp of the remote file from the\n                              remote HTTP/FTP server and if it is available,\n                              apply it to the local file.";

/// C++ `TEXT_CONNECT_TIMEOUT`
pub const TEXT_CONNECT_TIMEOUT: &str = " --connect-timeout=SEC        Set the connect timeout in seconds to establish\n                              connection to HTTP/FTP/proxy server. After the\n                              connection is established, this option makes no\n                              effect and --timeout option is used instead.";

/// C++ `TEXT_MAX_FILE_NOT_FOUND`
pub const TEXT_MAX_FILE_NOT_FOUND: &str = " --max-file-not-found=NUM     If aria2 receives `file not found' status from the\n                              remote HTTP/FTP servers NUM times without getting\n                              a single byte, then force the download to fail.\n                              Specify 0 to disable this option.\n                              This options is effective only when using\n                              HTTP/FTP servers. The number of retry attempt is\n                              counted toward --max-tries, so it should be\n                              configured too.";

/// C++ `TEXT_URI_SELECTOR`
pub const TEXT_URI_SELECTOR: &str = " --uri-selector=SELECTOR      Specify URI selection algorithm.\n                              If 'inorder' is given, URI is tried in the order\n                              appeared in the URI list.\n                              If 'feedback' is given, aria2 uses download speed\n                              observed in the previous downloads and choose\n                              fastest server in the URI list. This also\n                              effectively skips dead mirrors. The observed\n                              download speed is a part of performance profile\n                              of servers mentioned in --server-stat-of and\n                              --server-stat-if options.\n                              If 'adaptive' is given, selects one of the best\n                              mirrors for the first and reserved connections.\n                              For supplementary ones, it returns mirrors which\n                              has not been tested yet, and if each of them has\n                              already been tested, returns mirrors which has to\n                              be tested again. Otherwise, it doesn't select\n                              anymore mirrors. Like 'feedback', it uses a\n                              performance profile of servers.";

/// C++ `TEXT_SERVER_STAT_OF`
pub const TEXT_SERVER_STAT_OF: &str = " --server-stat-of=FILE        Specify the filename to which performance profile\n                              of the servers is saved. You can load saved data\n                              using --server-stat-if option.";

/// C++ `TEXT_SERVER_STAT_IF`
pub const TEXT_SERVER_STAT_IF: &str = " --server-stat-if=FILE        Specify the filename to load performance profile\n                              of the servers. The loaded data will be used in\n                              some URI selector such as 'feedback'.\n                              See also --uri-selector option";

/// C++ `TEXT_SERVER_STAT_TIMEOUT`
pub const TEXT_SERVER_STAT_TIMEOUT: &str = " --server-stat-timeout=SEC    Specifies timeout in seconds to invalidate\n                              performance profile of the servers since the last\n                              contact to them.";

/// C++ `TEXT_AUTO_SAVE_INTERVAL`
pub const TEXT_AUTO_SAVE_INTERVAL: &str = " --auto-save-interval=SEC     Save a control file(*.aria2) every SEC seconds.\n                              If 0 is given, a control file is not saved during\n                              download. aria2 saves a control file when it stops\n                              regardless of the value.";

/// C++ `TEXT_CERTIFICATE`
pub const TEXT_CERTIFICATE: &str = " --certificate=FILE           Use the client certificate in FILE.\n                              The certificate must be in PEM format.\n                              You may use --private-key option to specify the\n                              private key.";

/// C++ `TEXT_PRIVATE_KEY`
pub const TEXT_PRIVATE_KEY: &str = " --private-key=FILE           Use the private key in FILE.\n                              The private key must be decrypted and in PEM\n                              format. See also --certificate option.";

/// C++ `TEXT_CA_CERTIFICATE`
pub const TEXT_CA_CERTIFICATE: &str = " --ca-certificate=FILE        Use the certificate authorities in FILE to verify\n                              the peers. The certificate file must be in PEM\n                              format and can contain multiple CA certificates.\n                              Use --check-certificate option to enable\n                              verification.";

/// C++ `TEXT_CHECK_CERTIFICATE`
pub const TEXT_CHECK_CERTIFICATE: &str = " --check-certificate[=true|false] Verify the peer using certificates specified\n                              in --ca-certificate option.";

/// C++ `TEXT_NO_PROXY`
pub const TEXT_NO_PROXY: &str = " --no-proxy=DOMAINS           Specify comma separated hostnames, domains or\n                              network address with or without CIDR block where\n                              proxy should not be used.";

/// C++ `TEXT_USE_HEAD`
pub const TEXT_USE_HEAD: &str = " --use-head[=true|false]      Use HEAD method for the first request to the HTTP\n                              server.";

/// C++ `TEXT_NO_WANT_DIGEST_HEADER`
pub const TEXT_NO_WANT_DIGEST_HEADER: &str = " --no-want-digest-header[=true|false] Whether to disable Want-Digest header \n                              when doing requests.";

/// C++ `TEXT_CONTENT_DISPOSITION_DEFAULT_UTF8`
pub const TEXT_CONTENT_DISPOSITION_DEFAULT_UTF8: &str = " --content-disposition-default-utf8[=true|false] Handle quoted string in\n                              Content-Disposition header as UTF-8 instead of\n                              ISO-8859-1, for example, the filename parameter,\n                              but not the extended version filename*.";

/// C++ `TEXT_EVENT_POLL`
pub const TEXT_EVENT_POLL: &str = " --event-poll=POLL            Specify the method for polling events.";

/// C++ `TEXT_BT_EXTERNAL_IP`
pub const TEXT_BT_EXTERNAL_IP: &str = " --bt-external-ip=IPADDRESS   Specify the external IP address to use in\n                              BitTorrent download and DHT. It may be sent to\n                              BitTorrent tracker. For DHT, this option should\n                              be set to report that local node is downloading\n                              a particular torrent. This is critical to use\n                              DHT in a private network. Although this function\n                              is named 'external', it can accept any kind of IP\n                              addresses.";

/// C++ `TEXT_HTTP_AUTH_CHALLENGE`
pub const TEXT_HTTP_AUTH_CHALLENGE: &str = " --http-auth-challenge[=true|false] Send HTTP authorization header only when it\n                              is requested by the server. If false is set, then\n                              authorization header is always sent to the server.\n                              There is an exception: if username and password\n                              are embedded in URI, authorization header is\n                              always sent to the server regardless of this\n                              option.";

/// C++ `TEXT_INDEX_OUT`
pub const TEXT_INDEX_OUT: &str = " -O, --index-out=INDEX=PATH   Set file path for file with index=INDEX. You can\n                              find the file index using the --show-files option.\n                              PATH is a relative path to the path specified in\n                              --dir option. You can use this option multiple\n                              times.";

/// C++ `TEXT_DRY_RUN`
pub const TEXT_DRY_RUN: &str = " --dry-run[=true|false]       If true is given, aria2 just checks whether the\n                              remote file is available and doesn't download\n                              data. This option has effect on HTTP/FTP download.\n                              BitTorrent downloads are canceled if true is\n                              specified.";

/// C++ `TEXT_BT_TRACKER_INTERVAL`
pub const TEXT_BT_TRACKER_INTERVAL: &str = " --bt-tracker-interval=SEC    Set the interval in seconds between tracker\n                              requests. This completely overrides interval value\n                              and aria2 just uses this value and ignores the\n                              min interval and interval value in the response of\n                              tracker. If 0 is set, aria2 determines interval\n                              based on the response of tracker and the download\n                              progress.";

/// C++ `TEXT_ON_DOWNLOAD_COMPLETE`
pub const TEXT_ON_DOWNLOAD_COMPLETE: &str = " --on-download-complete=COMMAND Set the command to be executed after download\n                              completed.\n                              See --on-download-start option for the\n                              requirement of COMMAND.\n                              See also --on-download-stop option.";

/// C++ `TEXT_ON_DOWNLOAD_START`
pub const TEXT_ON_DOWNLOAD_START: &str = " --on-download-start=COMMAND  Set the command to be executed after download\n                              got started. aria2 passes 3 arguments to COMMAND:\n                              GID, the number of files and file path. See Event\n                              Hook in man page for more details.";

/// C++ `TEXT_ON_DOWNLOAD_PAUSE`
pub const TEXT_ON_DOWNLOAD_PAUSE: &str = " --on-download-pause=COMMAND  Set the command to be executed after download\n                              was paused.\n                              See --on-download-start option for the\n                              requirement of COMMAND.";

/// C++ `TEXT_ON_DOWNLOAD_ERROR`
pub const TEXT_ON_DOWNLOAD_ERROR: &str = " --on-download-error=COMMAND  Set the command to be executed after download\n                              aborted due to error.\n                              See --on-download-start option for the\n                              requirement of COMMAND.\n                              See also --on-download-stop option.";

/// C++ `TEXT_ON_DOWNLOAD_STOP`
pub const TEXT_ON_DOWNLOAD_STOP: &str = " --on-download-stop=COMMAND   Set the command to be executed after download\n                              stopped. You can override the command to be\n                              executed for particular download result using\n                              --on-download-complete and --on-download-error. If\n                              they are specified, command specified in this\n                              option is not executed.\n                              See --on-download-start option for the\n                              requirement of COMMAND.";

/// C++ `TEXT_BT_STOP_TIMEOUT`
pub const TEXT_BT_STOP_TIMEOUT: &str = " --bt-stop-timeout=SEC        Stop BitTorrent download if download speed is 0 in\n                              consecutive SEC seconds. If 0 is given, this\n                              feature is disabled.";

/// C++ `TEXT_BT_PRIORITIZE_PIECE`
pub const TEXT_BT_PRIORITIZE_PIECE: &str = " --bt-prioritize-piece=head[=SIZE],tail[=SIZE] Try to download first and last\n                              pieces of each file first. This is useful for\n                              previewing files. The argument can contain 2\n                              keywords:head and tail. To include both keywords,\n                              they must be separated by comma. These keywords\n                              can take one parameter, SIZE. For example, if\n                              head=SIZE is specified, pieces in the range of\n                              first SIZE bytes of each file get higher priority.\n                              tail=SIZE means the range of last SIZE bytes of\n                              each file. SIZE can include K or M(1K = 1024, 1M =\n                              1024K). If SIZE is omitted, SIZE=1M is used.";

/// C++ `TEXT_INTERFACE`
pub const TEXT_INTERFACE: &str = " --interface=INTERFACE        Bind sockets to given interface. You can specify\n                              interface name, IP address and hostname.";

/// C++ `TEXT_MULTIPLE_INTERFACE`
pub const TEXT_MULTIPLE_INTERFACE: &str = " --multiple-interface=INTERFACES Comma separated list of interfaces to bind\n                              sockets to. Requests will be split among the\n                              interfaces to achieve link aggregation. You can\n                              specify interface name, IP address and hostname.\n                              If --interface is used, this option will be\n                              ignored.";

/// C++ `TEXT_DISABLE_IPV6`
pub const TEXT_DISABLE_IPV6: &str = " --disable-ipv6[=true|false]  Disable IPv6.";

/// C++ `TEXT_BT_SAVE_METADATA`
pub const TEXT_BT_SAVE_METADATA: &str = " --bt-save-metadata[=true|false] Save metadata as .torrent file. This option has\n                              effect only when BitTorrent Magnet URI is used.\n                              The filename is hex encoded info hash with suffix\n                              .torrent. The directory to be saved is the same\n                              directory where download file is saved. If the\n                              same file already exists, metadata is not saved.\n                              See also --bt-metadata-only option.";

/// C++ `TEXT_HTTP_NO_CACHE`
pub const TEXT_HTTP_NO_CACHE: &str = " --http-no-cache[=true|false] Send Cache-Control: no-cache and Pragma: no-cache\n                              header to avoid cached content.  If false is\n                              given, these headers are not sent and you can add\n                              Cache-Control header with a directive you like\n                              using --header option.";

/// C++ `TEXT_BT_METADATA_ONLY`
pub const TEXT_BT_METADATA_ONLY: &str = " --bt-metadata-only[=true|false] Download metadata only. The file(s) described\n                              in metadata will not be downloaded. This option\n                              has effect only when BitTorrent Magnet URI is\n                              used. See also --bt-save-metadata option.";

/// C++ `TEXT_HUMAN_READABLE`
pub const TEXT_HUMAN_READABLE: &str = " --human-readable[=true|false] Print sizes and speed in human readable format\n                              (e.g., 1.2Ki, 3.4Mi) in the console readout.";

/// C++ `TEXT_BT_ENABLE_LPD`
pub const TEXT_BT_ENABLE_LPD: &str = " --bt-enable-lpd[=true|false] Enable Local Peer Discovery.";

/// C++ `TEXT_BT_LPD_INTERFACE`
pub const TEXT_BT_LPD_INTERFACE: &str = " --bt-lpd-interface=INTERFACE Use given interface for Local Peer Discovery. If\n                              this option is not specified, the default\n                              interface is chosen. You can specify interface\n                              name and IP address.";

/// C++ `TEXT_REUSE_URI`
pub const TEXT_REUSE_URI: &str = " --reuse-uri[=true|false]     Reuse already used URIs if no unused URIs are\n                              left.";

/// C++ `TEXT_ALL_PROXY_USER`
pub const TEXT_ALL_PROXY_USER: &str = " --all-proxy-user=USER        Set user for --all-proxy.";

/// C++ `TEXT_ALL_PROXY_PASSWD`
pub const TEXT_ALL_PROXY_PASSWD: &str = " --all-proxy-passwd=PASSWD    Set password for --all-proxy.";

/// C++ `TEXT_HTTP_PROXY_USER`
pub const TEXT_HTTP_PROXY_USER: &str = " --http-proxy-user=USER       Set user for --http-proxy.";

/// C++ `TEXT_HTTP_PROXY_PASSWD`
pub const TEXT_HTTP_PROXY_PASSWD: &str = " --http-proxy-passwd=PASSWD   Set password for --http-proxy.";

/// C++ `TEXT_HTTPS_PROXY_USER`
pub const TEXT_HTTPS_PROXY_USER: &str = " --https-proxy-user=USER      Set user for --https-proxy.";

/// C++ `TEXT_HTTPS_PROXY_PASSWD`
pub const TEXT_HTTPS_PROXY_PASSWD: &str = " --https-proxy-passwd=PASSWD  Set password for --https-proxy.";

/// C++ `TEXT_FTP_PROXY_USER`
pub const TEXT_FTP_PROXY_USER: &str = " --ftp-proxy-user=USER        Set user for --ftp-proxy.";

/// C++ `TEXT_FTP_PROXY_PASSWD`
pub const TEXT_FTP_PROXY_PASSWD: &str = " --ftp-proxy-passwd=PASSWD    Set password for --ftp-proxy.";

/// C++ `TEXT_REMOVE_CONTROL_FILE`
pub const TEXT_REMOVE_CONTROL_FILE: &str = " --remove-control-file[=true|false] Remove control file before download. Using\n                              with --allow-overwrite=true, download always\n                              starts from scratch. This will be useful for\n                              users behind proxy server which disables resume.";

/// C++ `TEXT_ALWAYS_RESUME`
pub const TEXT_ALWAYS_RESUME: &str = " --always-resume[=true|false] Always resume download. If true is given, aria2\n                              always tries to resume download and if resume is\n                              not possible, aborts download. If false is given,\n                              when all given URIs do not support resume or\n                              aria2 encounters N URIs which does not support\n                              resume (N is the value specified using\n                              --max-resume-failure-tries option), aria2\n                              downloads file from scratch.\n                              See --max-resume-failure-tries option.";

/// C++ `TEXT_MAX_RESUME_FAILURE_TRIES`
pub const TEXT_MAX_RESUME_FAILURE_TRIES: &str = " --max-resume-failure-tries=N When used with --always-resume=false, aria2\n                              downloads file from scratch when aria2 detects N\n                              number of URIs that does not support resume. If N\n                              is 0, aria2 downloads file from scratch when all\n                              given URIs do not support resume.\n                              See --always-resume option.";

/// C++ `TEXT_BT_TRACKER_TIMEOUT`
pub const TEXT_BT_TRACKER_TIMEOUT: &str = " --bt-tracker-timeout=SEC     Set timeout in seconds.";

/// C++ `TEXT_BT_TRACKER_CONNECT_TIMEOUT`
pub const TEXT_BT_TRACKER_CONNECT_TIMEOUT: &str = " --bt-tracker-connect-timeout=SEC Set the connect timeout in seconds to\n                              establish connection to tracker. After the\n                              connection is established, this option makes no\n                              effect and --bt-tracker-timeout option is used\n                              instead.";

/// C++ `TEXT_DHT_MESSAGE_TIMEOUT`
pub const TEXT_DHT_MESSAGE_TIMEOUT: &str = " --dht-message-timeout=SEC    Set timeout in seconds.";

/// C++ `TEXT_HTTP_ACCEPT_GZIP`
pub const TEXT_HTTP_ACCEPT_GZIP: &str = " --http-accept-gzip[=true|false] Send 'Accept-Encoding: deflate, gzip' request\n                              header and inflate response if remote server\n                              responds with 'Content-Encoding: gzip' or\n                              'Content-Encoding: deflate'.";

/// C++ `TEXT_SAVE_SESSION`
pub const TEXT_SAVE_SESSION: &str = " --save-session=FILE          Save error/unfinished downloads to FILE on exit.\n                              You can pass this output file to aria2c with -i\n                              option on restart. Please note that downloads\n                              added by aria2.addTorrent and aria2.addMetalink\n                              RPC method and whose metadata could not be saved\n                              as a file will not be saved. Downloads removed\n                              using aria2.remove and aria2.forceRemove will not\n                              be saved.";

/// C++ `TEXT_MAX_CONNECTION_PER_SERVER`
pub const TEXT_MAX_CONNECTION_PER_SERVER: &str = " -x, --max-connection-per-server=NUM The maximum number of connections to one\n                              server for each download.";

/// C++ `TEXT_MIN_SPLIT_SIZE`
pub const TEXT_MIN_SPLIT_SIZE: &str = " -k, --min-split-size=SIZE    aria2 does not split less than 2*SIZE byte range.\n                              For example, let's consider downloading 20MiB\n                              file. If SIZE is 10M, aria2 can split file into 2\n                              range [0-10MiB) and [10MiB-20MiB) and download it\n                              using 2 sources(if --split >= 2, of course).\n                              If SIZE is 15M, since 2*15M > 20MiB, aria2 does\n                              not split file and download it using 1 source.\n                              You can append K or M(1K = 1024, 1M = 1024K).";

/// C++ `TEXT_CONDITIONAL_GET`
pub const TEXT_CONDITIONAL_GET: &str = " --conditional-get[=true|false] Download file only when the local file is older\n                              than remote file. Currently, this function has\n                              many limitations. See man page for details.";

/// C++ `TEXT_ON_BT_DOWNLOAD_COMPLETE`
pub const TEXT_ON_BT_DOWNLOAD_COMPLETE: &str = " --on-bt-download-complete=COMMAND For BitTorrent, a command specified in\n                              --on-download-complete is called after download\n                              completed and seeding is over. On the other hand,\n                              this option sets the command to be executed after\n                              download completed but before seeding.\n                              See --on-download-start option for the\n                              requirement of COMMAND.";

/// C++ `TEXT_ENABLE_ASYNC_DNS6`
pub const TEXT_ENABLE_ASYNC_DNS6: &str = " --enable-async-dns6[=true|false] Enable IPv6 name resolution in asynchronous\n                              DNS resolver. This option will be ignored when\n                              --async-dns=false.";

/// C++ `TEXT_ENABLE_DHT6`
pub const TEXT_ENABLE_DHT6: &str = " --enable-dht6[=true|false]   Enable IPv6 DHT functionality.\n                              Use --dht-listen-port option to specify port\n                              number to listen on. See also --dht-listen-addr6\n                              option.";

/// C++ `TEXT_DHT_LISTEN_ADDR6`
pub const TEXT_DHT_LISTEN_ADDR6: &str = " --dht-listen-addr6=ADDR      Specify address to bind socket for IPv6 DHT. \n                              It should be a global unicast IPv6 address of the\n                              host.";

/// C++ `TEXT_DHT_ENTRY_POINT6`
pub const TEXT_DHT_ENTRY_POINT6: &str = " --dht-entry-point6=HOST:PORT Set host and port as an entry point to IPv6 DHT\n                              network.";

/// C++ `TEXT_DHT_FILE_PATH6`
pub const TEXT_DHT_FILE_PATH6: &str = " --dht-file-path6=PATH        Change the IPv6 DHT routing table file to PATH.";

/// C++ `TEXT_BT_TRACKER`
pub const TEXT_BT_TRACKER: &str = " --bt-tracker=URI[,...]       Comma separated list of additional BitTorrent\n                              tracker's announce URI. These URIs are not\n                              affected by --bt-exclude-tracker option because\n                              they are added after URIs in --bt-exclude-tracker\n                              option are removed.";

/// C++ `TEXT_BT_EXCLUDE_TRACKER`
pub const TEXT_BT_EXCLUDE_TRACKER: &str = " --bt-exclude-tracker=URI[,...] Comma separated list of BitTorrent tracker's\n                              announce URI to remove. You can use special value\n                              '*' which matches all URIs, thus removes all\n                              announce URIs. When specifying '*' in shell\n                              command-line, don't forget to escape or quote it.\n                              See also --bt-tracker option.";

/// C++ `TEXT_MAX_DOWNLOAD_RESULT`
pub const TEXT_MAX_DOWNLOAD_RESULT: &str = " --max-download-result=NUM    Set maximum number of download result kept in\n                              memory. The download results are completed/error/\n                              removed downloads. The download results are stored\n                              in FIFO queue and it can store at most NUM\n                              download results. When queue is full and new\n                              download result is created, oldest download result\n                              is removed from the front of the queue and new one\n                              is pushed to the back. Setting big number in this\n                              option may result high memory consumption after\n                              thousands of downloads. Specifying 0 means no\n                              download result is kept. Note that unfinished\n                              downloads are kept in memory regardless of this\n                              option value. See\n                              --keep-unfinished-download-result option.";

/// C++ `TEXT_ASYNC_DNS_SERVER`
pub const TEXT_ASYNC_DNS_SERVER: &str = " --async-dns-server=IPADDRESS[,...] Comma separated list of DNS server address\n                              used in asynchronous DNS resolver. Usually\n                              asynchronous DNS resolver reads DNS server\n                              addresses from /etc/resolv.conf. When this option\n                              is used, it uses DNS servers specified in this\n                              option instead of ones in /etc/resolv.conf. You\n                              can specify both IPv4 and IPv6 address. This\n                              option is useful when the system does not have\n                              /etc/resolv.conf and user does not have the\n                              permission to create it.";

/// C++ `TEXT_ENABLE_RPC`
pub const TEXT_ENABLE_RPC: &str = " --enable-rpc[=true|false]    Enable JSON-RPC/XML-RPC server.\n                              It is strongly recommended to set secret\n                              authorization token using --rpc-secret option.\n                              See also --rpc-listen-port option.";

/// C++ `TEXT_RPC_MAX_REQUEST_SIZE`
pub const TEXT_RPC_MAX_REQUEST_SIZE: &str = " --rpc-max-request-size=SIZE  Set max size of JSON-RPC/XML-RPC request. If aria2\n                              detects the request is more than SIZE bytes, it\n                              drops connection.";

/// C++ `TEXT_RPC_USER`
pub const TEXT_RPC_USER: &str = " --rpc-user=USER              Set JSON-RPC/XML-RPC user. This option will be\n                              deprecated in the future release. Migrate to\n                              --rpc-secret option as soon as possible.";

/// C++ `TEXT_RPC_PASSWD`
pub const TEXT_RPC_PASSWD: &str = " --rpc-passwd=PASSWD          Set JSON-RPC/XML-RPC password. This option will\n                              be deprecated in the future release. Migrate to\n                              --rpc-secret option as soon as possible.";

/// C++ `TEXT_RPC_LISTEN_ALL`
pub const TEXT_RPC_LISTEN_ALL: &str = " --rpc-listen-all[=true|false] Listen incoming JSON-RPC/XML-RPC requests on all\n                              network interfaces. If false is given, listen only\n                              on local loopback interface.";

/// C++ `TEXT_RPC_LISTEN_PORT`
pub const TEXT_RPC_LISTEN_PORT: &str = " --rpc-listen-port=PORT       Specify a port number for JSON-RPC/XML-RPC server\n                              to listen to.";

/// C++ `TEXT_SHOW_CONSOLE_READOUT`
pub const TEXT_SHOW_CONSOLE_READOUT: &str = " --show-console-readout[=true|false] Show console readout.";

/// C++ `TEXT_METALINK_BASE_URI`
pub const TEXT_METALINK_BASE_URI: &str = " --metalink-base-uri=URI      Specify base URI to resolve relative URI in\n                              metalink:url and metalink:metaurl element in a\n                              metalink file stored in local disk. If URI points\n                              to a directory, URI must end with '/'.\n";

/// C++ `TEXT_STREAM_PIECE_SELECTOR`
pub const TEXT_STREAM_PIECE_SELECTOR: &str = " --stream-piece-selector=SELECTOR Specify piece selection algorithm\n                              used in HTTP/FTP download. Piece means fixed\n                              length segment which is downloaded in parallel\n                              in segmented download. If 'default' is given,\n                              aria2 selects piece so that it reduces the\n                              number of establishing connection. This is\n                              reasonable default behaviour because\n                              establishing connection is an expensive\n                              operation.\n                              If 'inorder' is given, aria2 selects piece which\n                              has minimum index. Index=0 means first of the\n                              file. This will be useful to view movie while\n                              downloading it. --enable-http-pipelining option\n                              may be useful to reduce reconnection overhead.\n                              Please note that aria2 honors\n                              --min-split-size option, so it will be necessary\n                              to specify a reasonable value to\n                              --min-split-size option.\n                              If 'random' is given, aria2 selects piece\n                              randomly. Like 'inorder', --min-split-size\n                              option is honored.\n                              If 'geom' is given, at the beginning aria2\n                              selects piece which has minimum index like\n                              'inorder', but it exponentially increasingly\n                              keeps space from previously selected piece. This\n                              will reduce the number of establishing connection\n                              and at the same time it will download the\n                              beginning part of the file first. This will be\n                              useful to view movie while downloading it.";

/// C++ `TEXT_TRUNCATE_CONSOLE_READOUT`
pub const TEXT_TRUNCATE_CONSOLE_READOUT: &str = " --truncate-console-readout[=true|false] Truncate console readout to fit in\n                              a single line.";

/// C++ `TEXT_PAUSE`
pub const TEXT_PAUSE: &str = " --pause[=true|false]         Pause download after added. This option is\n                              effective only when --enable-rpc=true is given.";

/// C++ `TEXT_RPC_ALLOW_ORIGIN_ALL`
pub const TEXT_RPC_ALLOW_ORIGIN_ALL: &str = " --rpc-allow-origin-all[=true|false] Add Access-Control-Allow-Origin header\n                              field with value '*' to the RPC response.";

/// C++ `TEXT_DOWNLOAD_RESULT`
pub const TEXT_DOWNLOAD_RESULT: &str = " --download-result=OPT        This option changes the way \"Download Results\"\n                              is formatted. If OPT is 'default', print GID,\n                              status, average download speed and path/URI. If\n                              multiple files are involved, path/URI of first\n                              requested file is printed and remaining ones are\n                              omitted.\n                              If OPT is 'full', print GID, status, average\n                              download speed, percentage of progress and\n                              path/URI. The percentage of progress and\n                              path/URI are printed for each requested file in\n                              each row.\n                              If OPT is 'hide', \"Download Results\" is hidden.";

/// C++ `TEXT_HASH_CHECK_ONLY`
pub const TEXT_HASH_CHECK_ONLY: &str = " --hash-check-only[=true|false] If true is given, after hash check using\n                              --check-integrity option, abort download whether\n                              or not download is complete.";

/// C++ `TEXT_CHECKSUM`
pub const TEXT_CHECKSUM: &str = " --checksum=TYPE=DIGEST       Set checksum. TYPE is hash type. The supported\n                              hash type is listed in \"Hash Algorithms\" in\n                              \"aria2c -v\". DIGEST is hex digest.\n                              For example, setting sha-1 digest looks like\n                              this:\n                              sha-1=0192ba11326fe2298c8cb4de616f4d4140213838\n                              This option applies only to HTTP(S)/FTP\n                              downloads.";

/// C++ `TEXT_PIECE_LENGTH`
pub const TEXT_PIECE_LENGTH: &str = " --piece-length=LENGTH        Set a piece length for HTTP/FTP downloads. This\n                              is the boundary when aria2 splits a file. All\n                              splits occur at multiple of this length. This\n                              option will be ignored in BitTorrent downloads.\n                              It will be also ignored if Metalink file\n                              contains piece hashes.";

/// C++ `TEXT_STOP_WITH_PROCESS`
pub const TEXT_STOP_WITH_PROCESS: &str = " --stop-with-process=PID      Stop application when process PID is not running.\n                              This is useful if aria2 process is forked from a\n                              parent process. The parent process can fork aria2\n                              with its own pid and when parent process exits\n                              for some reason, aria2 can detect it and shutdown\n                              itself.";

/// C++ `TEXT_DEFERRED_INPUT`
pub const TEXT_DEFERRED_INPUT: &str = " --deferred-input[=true|false] If true is given, aria2 does not read all URIs\n                              and options from file specified by -i option at\n                              startup, but it reads one by one when it needs\n                              later. This may reduce memory usage if input\n                              file contains a lot of URIs to download.\n                              If false is given, aria2 reads all URIs and\n                              options at startup.";

/// C++ `TEXT_BT_REMOVE_UNSELECTED_FILE`
pub const TEXT_BT_REMOVE_UNSELECTED_FILE: &str = " --bt-remove-unselected-file[=true|false] Removes the unselected files when\n                              download is completed in BitTorrent. To\n                              select files, use --select-file option. If\n                              it is not used, all files are assumed to be\n                              selected. Please use this option with care\n                              because it will actually remove files from\n                              your disk.";

/// C++ `TEXT_ENABLE_MMAP`
pub const TEXT_ENABLE_MMAP: &str = " --enable-mmap[=true|false]   Map files into memory.";

/// C++ `TEXT_RPC_CERTIFICATE`
pub const TEXT_RPC_CERTIFICATE: &str = " --rpc-certificate=FILE       Use the certificate in FILE for RPC server.\n                              The certificate must be in PEM format.\n                              Use --rpc-private-key option to specify the\n                              private key. Use --rpc-secure option to enable\n                              encryption.";

/// C++ `TEXT_RPC_PRIVATE_KEY`
pub const TEXT_RPC_PRIVATE_KEY: &str = " --rpc-private-key=FILE       Use the private key in FILE for RPC server.\n                              The private key must be decrypted and in PEM\n                              format. Use --rpc-secure option to enable\n                              encryption. See also --rpc-certificate option.";

/// C++ `TEXT_RPC_SECURE`
pub const TEXT_RPC_SECURE: &str = " --rpc-secure[=true|false]    RPC transport will be encrypted by SSL/TLS.\n                              The RPC clients must use https scheme to access\n                              the server. For WebSocket client, use wss\n                              scheme. Use --rpc-certificate and\n                              --rpc-private-key options to specify the\n                              server certificate and private key.";

/// C++ `TEXT_RPC_SAVE_UPLOAD_METADATA`
pub const TEXT_RPC_SAVE_UPLOAD_METADATA: &str = " --rpc-save-upload-metadata[=true|false] Save the uploaded torrent or\n                              metalink metadata in the directory specified\n                              by --dir option. The filename consists of\n                              SHA-1 hash hex string of metadata plus\n                              extension. For torrent, the extension is\n                              '.torrent'. For metalink, it is '.meta4'.\n                              If false is given to this option, the\n                              downloads added by aria2.addTorrent or\n                              aria2.addMetalink will not be saved by\n                              --save-session option.";

/// C++ `TEXT_FORCE_SAVE`
pub const TEXT_FORCE_SAVE: &str = " --force-save[=true|false]    Save download with --save-session option even\n                              if the download is completed or removed. This\n                              option also saves control file in that\n                              situations. This may be useful to save\n                              BitTorrent seeding which is recognized as\n                              completed state.";

/// C++ `TEXT_SAVE_NOT_FOUND`
pub const TEXT_SAVE_NOT_FOUND: &str = " --save-not-found[=true|false] Save download with --save-session option even\n                              if the file was not found on the server. This\n                              option also saves control file in that\n                              situations.";

/// C++ `TEXT_DISK_CACHE`
pub const TEXT_DISK_CACHE: &str = " --disk-cache=SIZE            Enable disk cache. If SIZE is 0, the disk cache\n                              is disabled. This feature caches the downloaded\n                              data in memory, which grows to at most SIZE\n                              bytes. The cache storage is created for aria2\n                              instance and shared by all downloads. The one\n                              advantage of the disk cache is reduce the disk\n                              I/O because the data are written in larger unit\n                              and it is reordered by the offset of the file.\n                              If hash checking is involved and the data are\n                              cached in memory, we don't need to read them\n                              from the disk.\n                              SIZE can include K or M(1K = 1024, 1M = 1024K).";

/// C++ `TEXT_GID`
pub const TEXT_GID: &str = " --gid=GID                    Set GID manually. aria2 identifies each\n                              download by the ID called GID. The GID must be\n                              hex string of 16 characters, thus [0-9a-fA-F]\n                              are allowed and leading zeros must not be\n                              stripped. The GID all 0 is reserved and must\n                              not be used. The GID must be unique, otherwise\n                              error is reported and the download is not added.\n                              This option is useful when restoring the\n                              sessions saved using --save-session option. If\n                              this option is not used, new GID is generated\n                              by aria2.";

/// C++ `TEXT_CONSOLE_LOG_LEVEL`
pub const TEXT_CONSOLE_LOG_LEVEL: &str = " --console-log-level=LEVEL    Set log level to output to console.";

/// C++ `TEXT_SAVE_SESSION_INTERVAL`
pub const TEXT_SAVE_SESSION_INTERVAL: &str = " --save-session-interval=SEC  Save error/unfinished downloads to a file\n                              specified by --save-session option every SEC\n                              seconds. If 0 is given, file will be saved only\n                              when aria2 exits.";

/// C++ `TEXT_ENABLE_COLOR`
pub const TEXT_ENABLE_COLOR: &str = " --enable-color[=true|false]  Enable color output for a terminal.";

/// C++ `TEXT_RPC_SECRET`
pub const TEXT_RPC_SECRET: &str = " --rpc-secret=TOKEN           Set RPC secret authorization token.";

/// C++ `TEXT_DSCP`
pub const TEXT_DSCP: &str = " --dscp=DSCP                  Set DSCP value in outgoing IP packets of\n                              BitTorrent traffic for QoS. This parameter sets\n                              only DSCP bits in TOS field of IP packets,\n                              not the whole field. If you take values\n                              from /usr/include/netinet/ip.h divide them by 4\n                              (otherwise values would be incorrect, e.g. your\n                              CS1 class would turn into CS4). If you take\n                              commonly used values from RFC, network vendors'\n                              documentation, Wikipedia or any other source,\n                              use them as they are.";

/// C++ `TEXT_RLIMIT_NOFILE`
pub const TEXT_RLIMIT_NOFILE: &str = " --rlimit-nofile=NUM          Set the soft limit of open file descriptors.\n                              This open will only have effect when:\n                                a) The system supports it (posix)\n                                b) The limit does not exceed the hard limit.\n                                c) The specified limit is larger than the\n                                   current soft limit.\n                              This is equivalent to setting nofile via ulimit,\n                              except that it will never decrease the limit.";

/// C++ `TEXT_PAUSE_METADATA`
pub const TEXT_PAUSE_METADATA: &str = " --pause-metadata[=true|false]\n                              Pause downloads created as a result of metadata\n                              download. There are 3 types of metadata\n                              downloads in aria2: (1) downloading .torrent\n                              file. (2) downloading torrent metadata using\n                              magnet link. (3) downloading metalink file.\n                              These metadata downloads will generate downloads\n                              using their metadata. This option pauses these\n                              subsequent downloads. This option is effective\n                              only when --enable-rpc=true is given.";

/// C++ `TEXT_BT_DETACH_SEED_ONLY`
pub const TEXT_BT_DETACH_SEED_ONLY: &str = " --bt-detach-seed-only[=true|false]\n                              Exclude seed only downloads when counting\n                              concurrent active downloads (See -j option).\n                              This means that if -j3 is given and this option\n                              is turned on and 3 downloads are active and one\n                              of those enters seed mode, then it is excluded\n                              from active download count (thus it becomes 2),\n                              and the next download waiting in queue gets\n                              started. But be aware that seeding item is still\n                              recognized as active download in RPC method.";

/// C++ `TEXT_MIN_TLS_VERSION`
pub const TEXT_MIN_TLS_VERSION: &str = " --min-tls-version=VERSION    Specify minimum SSL/TLS version to enable.";

/// C++ `TEXT_BT_FORCE_ENCRYPTION`
pub const TEXT_BT_FORCE_ENCRYPTION: &str = " --bt-force-encryption[=true|false]\n                              Requires BitTorrent message payload encryption\n                              with arc4. This is a shorthand of\n                              --bt-require-crypto --bt-min-crypto-level=arc4.\n                              If true is given, deny legacy BitTorrent\n                              handshake and only use Obfuscation handshake and\n                              always encrypt message payload.";

/// C++ `TEXT_SSH_HOST_KEY_MD`
pub const TEXT_SSH_HOST_KEY_MD: &str = " --ssh-host-key-md=TYPE=DIGEST\n                              Set checksum for SSH host public key. TYPE is\n                              hash type. The supported hash type is sha-1 or\n                              md5. DIGEST is hex digest. For example:\n                              sha-1=b030503d4de4539dc7885e6f0f5e256704edf4c3\n                              This option can be used to validate server's\n                              public key when SFTP is used. If this option is\n                              not set, which is default, no validation takes\n                              place.";

/// C++ `TEXT_SOCKET_RECV_BUFFER_SIZE`
pub const TEXT_SOCKET_RECV_BUFFER_SIZE: &str = " --socket-recv-buffer-size=SIZE\n                              Set the maximum socket receive buffer in bytes.\n                              Specifying 0 will disable this option. This value\n                              will be set to socket file descriptor using\n                              SO_RCVBUF socket option with setsockopt() call.";

/// C++ `TEXT_BT_ENABLE_HOOK_AFTER_HASH_CHECK`
pub const TEXT_BT_ENABLE_HOOK_AFTER_HASH_CHECK: &str = " --bt-enable-hook-after-hash-check[=true|false] Allow hook command invocation\n                              after hash check (see -V option) in BitTorrent\n                              download. By default, when hash check succeeds,\n                              the command given by --on-bt-download-complete\n                              is executed. To disable this action, give false\n                              to this option.";

/// C++ `TEXT_MAX_MMAP_LIMIT`
pub const TEXT_MAX_MMAP_LIMIT: &str = " --max-mmap-limit=SIZE        Set the maximum file size to enable mmap (see\n                              --enable-mmap option). The file size is\n                              determined by the sum of all files contained in\n                              one download. For example, if a download\n                              contains 5 files, then file size is the total\n                              size of those files. If file size is strictly\n                              greater than the size specified in this option,\n                              mmap will be disabled.";

/// C++ `TEXT_STDERR`
pub const TEXT_STDERR: &str = " --stderr[=true|false]        Redirect all console output that would be\n                              otherwise printed in stdout to stderr.";

/// C++ `TEXT_KEEP_UNFINISHED_DOWNLOAD_RESULT`
pub const TEXT_KEEP_UNFINISHED_DOWNLOAD_RESULT: &str = " --keep-unfinished-download-result[=true|false]\n                              Keep unfinished download results even if doing\n                              so exceeds --max-download-result. This is useful\n                              if all unfinished downloads must be saved in\n                              session file (see --save-session option). Please\n                              keep in mind that there is no upper bound to the\n                              number of unfinished download result to keep. If\n                              that is undesirable, turn this option off.";

/// C++ `TEXT_BT_LOAD_SAVED_METADATA`
pub const TEXT_BT_LOAD_SAVED_METADATA: &str = " --bt-load-saved-metadata[=true|false]\n                              Before getting torrent metadata from DHT when\n                              downloading with magnet link, first try to read\n                              file saved by --bt-save-metadata option. If it is\n                              successful, then skip downloading metadata from\n                              DHT.";