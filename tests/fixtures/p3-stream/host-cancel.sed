# Start and cancel a copy as soon as the host has its end. The original
# operations later in the trace must succeed on the same ends.
/"method":"test:p3s\/host.sum"/a\
{"side":{"Host":"#stream-3"},"HostRead":{"capacity":0}}\
{"side":{"Host":"#stream-3"},"HostDone":{"count":0,"items":"[]","result":"Cancelled"}}

/"Ret":.*"ret":"#future-1"/a\
{"side":{"Host":"#future-1"},"HostWrite":{"items":"[1]"}}\
{"side":{"Host":"#future-1"},"HostDone":{"count":0,"items":null,"result":"Cancelled"}}

/"method":"test:p3s\/api.count"/a\
{"side":{"Host":"#stream-4"},"HostWrite":{"items":"[1]"}}\
{"side":{"Host":"#stream-4"},"HostDone":{"count":0,"items":null,"result":"Cancelled"}}
